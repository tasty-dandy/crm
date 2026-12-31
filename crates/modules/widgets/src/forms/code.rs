//! From the TypeScript of a form to what a browser runs. The code is only ever read
//! here: nothing of it runs on the server.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use crm_kernel::Error;
use oxc_allocator::Allocator;
use oxc_ast::AstKind;
use oxc_ast::ast::{
    BindingPattern, CallExpression, ExportAllDeclaration, ExportNamedDeclaration, Expression,
    ForStatementLeft, FormalParameters, ImportDeclaration, ImportDeclarationSpecifier,
    ImportExpression, Program, Statement, StringLiteral,
};
use oxc_ast_visit::{Visit, walk};
use oxc_codegen::Codegen;
use oxc_diagnostics::OxcDiagnostic;
use oxc_parser::Parser;
use oxc_semantic::{NodeId, Semantic, SemanticBuilder, SymbolId};
use oxc_span::{GetSpan, SourceType, Span};
use oxc_transformer::{TransformOptions, Transformer};

use crate::Reason;

/// Content of each file, by name.
pub type Files = BTreeMap<String, String>;

/// What the CRM supplies to the code.
const CRM: &str = "crm";
/// Its function that a form gives its drawing to.
const WIDGET: &str = "widget";
/// Before the name of what a file imports, in the code that a browser gets: the
/// frame puts the address of the file there. The same in
/// `web/public/form.html`.
const FILE: &str = "crm-file://";
/// What each turn of a loop calls: a loop without any end stops there. The same in
/// `web/public/form.html`.
const TURN: &str = "__crm_turn();";

/// A file, ready for a browser.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
#[ts(export, rename = "FormScript")]
pub struct Script {
    pub name: String,
    pub code: String,
}

/// What is wrong in a file, and where.
#[derive(Debug, PartialEq, Eq)]
pub struct Problem {
    pub file: String,
    pub reason: Reason,
}

impl From<Problem> for Error {
    fn from(Problem { file, reason }: Problem) -> Self {
        Error::invalid(reason).on(format!("files.{file}"))
    }
}

/// The files that the main one needs, each after those that it imports: that one is
/// the last. `places` are the keys that a row has.
pub fn compile(files: &Files, main: &str, places: &[&str]) -> Result<Vec<Script>, Problem> {
    let mut compiler = Compiler {
        files,
        main,
        places,
        done: Vec::new(),
        around: Vec::new(),
    };
    compiler.add(main)?;
    Ok(compiler.done)
}

struct Compiler<'a> {
    files: &'a Files,
    main: &'a str,
    places: &'a [&'a str],
    done: Vec<Script>,
    /// Those that are waiting for what they import.
    around: Vec<String>,
}

impl Compiler<'_> {
    fn add(&mut self, name: &str) -> Result<(), Problem> {
        if self.done.iter().any(|script| script.name == name) {
            return Ok(());
        }
        let source = self.files.get(name).map_or("", String::as_str);
        let problem = |reason| Problem {
            file: name.to_owned(),
            reason,
        };
        self.around.push(name.to_owned());
        let read = self.read(name, source).map_err(problem)?;
        for (needed, span) in &read.imports {
            if self.around.contains(needed) {
                return Err(problem(Reason::CodeCircle {
                    line: line(source, *span),
                    name: needed.clone(),
                }));
            }
            self.add(needed)?;
        }
        self.around.pop();
        let code = print(name, &read.guarded).map_err(problem)?;
        self.done.push(Script {
            name: name.to_owned(),
            code,
        });
        Ok(())
    }

    /// Checks a file as it was written, and finds what it imports.
    fn read(&self, name: &str, source: &str) -> Result<Read, Reason> {
        let allocator = Allocator::default();
        let program = parse(&allocator, name, source)?;
        let built = SemanticBuilder::new()
            .with_check_syntax_error(true)
            .with_build_nodes(true)
            .build(&program);
        if let Some(error) = built.diagnostics.into_iter().next() {
            return Err(syntax(source, &error));
        }
        let mut found = Found::default();
        found.visit_program(&program);
        if let Some(span) = found.unknown {
            return Err(Reason::CodeImportComputed {
                line: line(source, span),
            });
        }
        let mut imports = Vec::new();
        for (specifier, span) in found.imports {
            if specifier == CRM {
                continue;
            }
            match self.file(&specifier) {
                Some(file) => imports.push((file, span)),
                None => {
                    return Err(Reason::CodeImportUnknown {
                        line: line(source, span),
                        name: specifier,
                    });
                }
            }
        }
        if name == self.main {
            let widget = imported(&program, WIDGET).ok_or(Reason::CodeDrawsNothing)?;
            let mut rows = Rows {
                semantic: &built.semantic,
                places: self.places,
                seen: HashSet::new(),
                unknown: None,
            };
            rows.of_widget(widget);
            if let Some((place, span)) = rows.unknown {
                return Err(Reason::CodeUnknownPlace {
                    line: line(source, span),
                    place,
                    places: self.places.iter().map(|&key| key.to_owned()).collect(),
                });
            }
        }
        let mut names: HashMap<String, String> = HashMap::new();
        names.insert(CRM.to_owned(), CRM.to_owned());
        let guarded = found.edits.applied(source, |specifier| {
            let name = match specifier {
                CRM => CRM.to_owned(),
                other => self.file(other).unwrap_or_default(),
            };
            format!("\"{FILE}{name}\"")
        });
        Ok(Read { imports, guarded })
    }

    /// The file that an import leads to. The end of its name can be left out.
    fn file(&self, specifier: &str) -> Option<String> {
        let name = specifier.strip_prefix("./")?;
        let names = [name.to_owned(), format!("{name}.ts"), format!("{name}.js")];
        names.into_iter().find(|name| self.files.contains_key(name))
    }
}

struct Read {
    imports: Vec<(String, Span)>,
    /// The source, where loops cannot go on for ever and imports lead to files.
    guarded: String,
}

fn parse<'a>(allocator: &'a Allocator, name: &str, source: &'a str) -> Result<Program<'a>, Reason> {
    let kind = match name.ends_with(".ts") {
        true => SourceType::ts(),
        false => SourceType::mjs(),
    };
    let parsed = Parser::new(allocator, source, kind).parse();
    match parsed.diagnostics.into_iter().next() {
        Some(error) => Err(syntax(source, &error)),
        None => Ok(parsed.program),
    }
}

/// The types go away, and what only TypeScript has becomes JavaScript.
fn print(name: &str, source: &str) -> Result<String, Reason> {
    let allocator = Allocator::default();
    let mut program = parse(&allocator, name, source)?;
    let scoping = SemanticBuilder::new()
        .with_enum_eval(true)
        .build(&program)
        .semantic
        .into_scoping();
    let options = TransformOptions::default();
    let done = Transformer::new(&allocator, Path::new(name), &options)
        .build_with_scoping(scoping, &mut program);
    match done.diagnostics.into_iter().next() {
        Some(error) => Err(syntax(source, &error)),
        None => Ok(Codegen::new().build(&program).code),
    }
}

fn syntax(source: &str, error: &OxcDiagnostic) -> Reason {
    let start = error.labels.iter().next().map_or(0, |label| label.offset());
    Reason::CodeSyntax {
        line: line_at(source, usize::try_from(start).unwrap_or(0)),
        message: error.message.to_string(),
    }
}

fn line(source: &str, span: Span) -> usize {
    line_at(source, span.start as usize)
}

/// From 1.
fn line_at(source: &str, start: usize) -> usize {
    let before = source.as_bytes().iter().take(start);
    before.filter(|&&byte| byte == b'\n').count() + 1
}

/// The name that something of the CRM has in a file that imports it.
fn imported(program: &Program, name: &str) -> Option<SymbolId> {
    let imports = program.body.iter().filter_map(|statement| match statement {
        Statement::ImportDeclaration(import) if import.source.value == CRM => Some(import),
        _ => None,
    });
    let mut specifiers = imports.flat_map(|import| import.specifiers.iter().flatten());
    specifiers.find_map(|specifier| match specifier {
        ImportDeclarationSpecifier::ImportSpecifier(one) if one.imported.name() == name => {
            one.local.symbol_id.get()
        }
        _ => None,
    })
}

/// What to write elsewhere in a file. No line moves.
#[derive(Default)]
struct Edits {
    /// Where something is added.
    added: Vec<(usize, &'static str)>,
    /// The names between quotes that imports have.
    imports: Vec<(Span, String)>,
}

impl Edits {
    /// Each turn of the loop with this body calls something first.
    fn turn(&mut self, body: &Statement) {
        let span = body.span();
        let (start, end) = (span.start as usize, span.end as usize);
        if matches!(body, Statement::BlockStatement(_)) {
            self.added.push((start + 1, TURN));
        } else {
            self.added.push((start, "{__crm_turn();"));
            self.added.push((end, "}"));
        }
    }

    fn applied(mut self, source: &str, to: impl Fn(&str) -> String) -> String {
        // Those at the same place stay in their order: an outer loop comes first.
        self.added.sort_by_key(|(at, _)| *at);
        self.imports.sort_by_key(|(span, _)| span.start);
        let mut text = String::with_capacity(source.len() + 64);
        let mut from = 0;
        let mut imports = self.imports.into_iter().peekable();
        let mut write = |text: &mut String, until: usize| {
            while let Some((span, name)) =
                imports.next_if(|(span, _)| (span.start as usize) < until)
            {
                text.push_str(&source[from..span.start as usize]);
                text.push_str(&to(&name));
                from = span.end as usize;
            }
            text.push_str(&source[from..until]);
            from = until;
        };
        for (at, added) in self.added {
            write(&mut text, at);
            text.push_str(added);
        }
        write(&mut text, source.len());
        text
    }
}

/// What a file imports, and its loops.
#[derive(Default)]
struct Found {
    imports: Vec<(String, Span)>,
    /// An import that only running the code could tell.
    unknown: Option<Span>,
    edits: Edits,
}

impl Found {
    fn import(&mut self, source: &StringLiteral) {
        let name = source.value.to_string();
        self.imports.push((name.clone(), source.span));
        self.edits.imports.push((source.span, name));
    }
}

impl<'a> Visit<'a> for Found {
    fn visit_import_declaration(&mut self, import: &ImportDeclaration<'a>) {
        self.import(&import.source);
    }

    fn visit_export_all_declaration(&mut self, export: &ExportAllDeclaration<'a>) {
        self.import(&export.source);
    }

    fn visit_export_named_declaration(&mut self, export: &ExportNamedDeclaration<'a>) {
        if let Some(source) = &export.source {
            self.import(source);
        }
        walk::walk_export_named_declaration(self, export);
    }

    fn visit_import_expression(&mut self, import: &ImportExpression<'a>) {
        match &import.source {
            Expression::StringLiteral(source) => self.import(source),
            other => self.unknown = self.unknown.or(Some(other.span())),
        }
        walk::walk_import_expression(self, import);
    }

    fn visit_statement(&mut self, statement: &Statement<'a>) {
        match statement {
            Statement::ForStatement(one) => self.edits.turn(&one.body),
            Statement::ForInStatement(one) => self.edits.turn(&one.body),
            Statement::ForOfStatement(one) => self.edits.turn(&one.body),
            Statement::WhileStatement(one) => self.edits.turn(&one.body),
            Statement::DoWhileStatement(one) => self.edits.turn(&one.body),
            _ => {}
        }
        walk::walk_statement(self, statement);
    }
}

/// What something in the code is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Is {
    /// What a drawing gets.
    Given,
    Rows,
    Row,
}

/// Follows the rows that a drawing gets, to find those of its places that the form
/// does not have. What it cannot follow is told once the code runs.
struct Rows<'s, 'a> {
    semantic: &'s Semantic<'a>,
    places: &'s [&'s str],
    seen: HashSet<(NodeId, Is)>,
    unknown: Option<(String, Span)>,
}

/// That give some of the rows.
const SOME: [&str; 8] = [
    "filter",
    "slice",
    "concat",
    "sort",
    "toSorted",
    "reverse",
    "toReversed",
    "toSpliced",
];
/// That give one of them.
const ONE: [&str; 5] = ["at", "find", "findLast", "pop", "shift"];
/// What everything has.
const COMMON: [&str; 4] = ["constructor", "hasOwnProperty", "toString", "valueOf"];

impl<'a> Rows<'_, 'a> {
    fn of_widget(&mut self, widget: SymbolId) {
        for node in self.uses(widget) {
            if let AstKind::CallExpression(call) = self.semantic.nodes().parent_kind(node) {
                self.given(call, 0, &[(0, Is::Given)]);
            }
        }
    }

    fn uses(&self, symbol: SymbolId) -> Vec<NodeId> {
        let uses = self.semantic.symbol_references(symbol);
        uses.map(|reference| reference.node_id()).collect()
    }

    /// The function given to a call gets this in these parameters.
    fn given(&mut self, call: &CallExpression<'a>, argument: usize, gets: &[(usize, Is)]) {
        let function = call
            .arguments
            .get(argument)
            .and_then(|one| one.as_expression());
        let parameters: &FormalParameters<'a> = match function.map(Expression::without_parentheses)
        {
            Some(Expression::ArrowFunctionExpression(function)) => &function.params,
            Some(Expression::FunctionExpression(function)) => &function.params,
            _ => return,
        };
        for (index, is) in gets {
            if let Some(parameter) = parameters.items.get(*index) {
                self.named(&parameter.pattern, *is);
            }
        }
    }

    /// It has this name, or its parts have these.
    fn named(&mut self, pattern: &BindingPattern<'a>, is: Is) {
        match pattern {
            BindingPattern::BindingIdentifier(name) => {
                for node in name
                    .symbol_id
                    .get()
                    .map(|id| self.uses(id))
                    .unwrap_or_default()
                {
                    self.used(node, is);
                }
            }
            BindingPattern::ObjectPattern(parts) => {
                for part in &parts.properties {
                    let Some(key) = part.key.static_name() else {
                        continue;
                    };
                    match is {
                        Is::Given if key == "rows" => self.named(&part.value, Is::Rows),
                        Is::Row => self.place(&key, part.key.span()),
                        _ => {}
                    }
                }
            }
            BindingPattern::ArrayPattern(parts) if is == Is::Rows => {
                for part in parts.elements.iter().flatten() {
                    self.named(part, Is::Row);
                }
            }
            BindingPattern::AssignmentPattern(one) => self.named(&one.left, is),
            BindingPattern::ArrayPattern(_) => {}
        }
    }

    /// Looks at what is done with it there.
    fn used(&mut self, node: NodeId, is: Is) {
        if !self.seen.insert((node, is)) {
            return;
        }
        let nodes = self.semantic.nodes();
        let (at, parent) = (nodes.kind(node).span(), nodes.parent_id(node));
        match nodes.kind(parent) {
            AstKind::ParenthesizedExpression(_)
            | AstKind::TSNonNullExpression(_)
            | AstKind::TSAsExpression(_)
            | AstKind::TSSatisfiesExpression(_) => self.used(parent, is),
            AstKind::VariableDeclarator(one)
                if one.init.as_ref().is_some_and(|i| i.span() == at) =>
            {
                self.named(&one.id, is);
            }
            AstKind::ForOfStatement(turn) if is == Is::Rows && turn.right.span() == at => {
                if let ForStatementLeft::VariableDeclaration(declared) = &turn.left {
                    for one in &declared.declarations {
                        self.named(&one.id, Is::Row);
                    }
                }
            }
            AstKind::ComputedMemberExpression(member) if member.object.span() == at => {
                match (is, member.expression.without_parentheses()) {
                    (Is::Row, Expression::StringLiteral(key)) => self.place(&key.value, key.span),
                    (Is::Rows, _) => self.used(parent, Is::Row),
                    _ => {}
                }
            }
            AstKind::StaticMemberExpression(member) if member.object.span() == at => {
                let name = member.property.name.as_str();
                match is {
                    Is::Given if name == "rows" => self.used(parent, Is::Rows),
                    Is::Given => {}
                    Is::Row => self.place(name, member.property.span),
                    Is::Rows => self.method(parent, name),
                }
            }
            _ => {}
        }
    }

    /// `member`: a function of the rows.
    fn method(&mut self, member: NodeId, name: &str) {
        let nodes = self.semantic.nodes();
        let parent = nodes.parent_id(member);
        let AstKind::CallExpression(call) = nodes.kind(parent) else {
            return;
        };
        if call.callee.span() != nodes.kind(member).span() {
            return;
        }
        match name {
            "sort" | "toSorted" => self.given(call, 0, &[(0, Is::Row), (1, Is::Row)]),
            "reduce" | "reduceRight" => self.given(call, 0, &[(1, Is::Row)]),
            _ => self.given(call, 0, &[(0, Is::Row)]),
        }
        if SOME.contains(&name) {
            self.used(parent, Is::Rows);
        } else if ONE.contains(&name) {
            self.used(parent, Is::Row);
        }
    }

    fn place(&mut self, key: &str, span: Span) {
        if self.places.contains(&key) || COMMON.contains(&key) {
            return;
        }
        // The first one of the file.
        if self
            .unknown
            .as_ref()
            .is_none_or(|(_, known)| span.start < known.start)
        {
            self.unknown = Some((key.to_owned(), span));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLACES: [&str; 2] = ["label", "value"];

    fn files(files: &[(&str, &str)]) -> Files {
        let own = |(name, code): &(&str, &str)| ((*name).to_owned(), (*code).to_owned());
        files.iter().map(own).collect()
    }

    fn compiled(all: &[(&str, &str)]) -> Result<Vec<Script>, Problem> {
        compile(&files(all), "funnel.ts", &PLACES)
    }

    fn refused(code: &str) -> Reason {
        compiled(&[("funnel.ts", code)]).unwrap_err().reason
    }

    const FUNNEL: &str = r#"import { widget, bar } from "crm";

type Kind = "won" | "lost";
widget(({ rows, theme, open }) => {
  for (const row of rows) {
    bar(row.label, row.value as number, theme.primary).onClick(() => open(row));
  }
});
"#;

    #[test]
    fn types_go_away_and_loops_end() {
        let scripts = compiled(&[("funnel.ts", FUNNEL)]).unwrap();
        assert_eq!(scripts.len(), 1);
        let code = &scripts[0].code;
        assert!(code.contains(r#"from "crm-file://crm""#), "{code}");
        assert!(code.contains("__crm_turn();"), "{code}");
        assert!(
            !code.contains("Kind") && !code.contains("as number"),
            "{code}"
        );
    }

    #[test]
    fn every_loop_is_counted() {
        let loops = "import { widget } from \"crm\";\nwidget(() => {});\n\
                     for (;;) for (const x of []) x;\nwhile (true);\ndo x: for (const k in {}) { continue x }\nwhile (0)\nvar x = 0";
        let code = &compiled(&[("funnel.ts", loops)]).unwrap()[0].code;
        assert_eq!(code.matches("__crm_turn()").count(), 5, "{code}");
    }

    #[test]
    fn a_place_that_is_not_there_is_told_with_its_line() {
        let unknown = |line, place: &str| Reason::CodeUnknownPlace {
            line,
            place: place.to_owned(),
            places: vec!["label".to_owned(), "value".to_owned()],
        };
        let wrong = FUNNEL.replace("row.value", "row.valeur");
        assert_eq!(refused(&wrong), unknown(6, "valeur"));
        for (code, place) in [
            ("widget(({ rows }) => { rows.map((row) => row.a) })", "a"),
            (
                "widget(({ rows }) => { rows.map(({ label, b }) => b) })",
                "b",
            ),
            (
                "widget((it) => { it.rows.filter((r) => r.value).forEach((r) => r.c) })",
                "c",
            ),
            (
                "widget(({ rows: all }) => { const [first] = all; first.d })",
                "d",
            ),
            (
                "widget(function ({ rows }) { const one = rows[0]!; one[\"e\"] })",
                "e",
            ),
            (
                "widget(({ rows }) => { rows.reduce((sum, row) => sum + row.f, 0) })",
                "f",
            ),
            (
                "widget(({ rows }) => { rows.toSorted((a, b) => a.value - b.g) })",
                "g",
            ),
        ] {
            let code = format!("import {{ widget }} from \"crm\";\n{code}");
            assert_eq!(refused(&code), unknown(2, place), "{code}");
        }
        // What it does not know is not refused.
        let code = "import { widget as w } from \"crm\";\n\
                    w(({ rows, text }) => { const by = {}; for (const row of rows) by[row.label] = row.toString(); by.other; rows.length })";
        compiled(&[("funnel.ts", code)]).unwrap();
    }

    #[test]
    fn an_error_has_its_line() {
        let Reason::CodeSyntax { line, .. } =
            refused("import { widget } from \"crm\";\n\nwidget(({")
        else {
            panic!("another reason");
        };
        assert_eq!(line, 3);
        assert!(matches!(
            refused("const a = 1; const a = 2;"),
            Reason::CodeSyntax { line: 1, .. }
        ));
        assert_eq!(refused("const a = 1;"), Reason::CodeDrawsNothing);
    }

    #[test]
    fn only_the_files_of_the_form_are_imported() {
        let main = "import { widget } from \"crm\";\nimport { far } from \"./scale\";\nimport \"./d3.js\";\nwidget(() => far());";
        let scale = "import \"./d3.js\";\nexport const far = (): number => 1;";
        let all = [
            ("funnel.ts", main),
            ("scale.ts", scale),
            ("d3.js", "globalThis.d3 = 1"),
            ("unused.js", "("),
        ];
        let scripts = compiled(&all).unwrap();
        let names: Vec<_> = scripts.iter().map(|script| script.name.as_str()).collect();
        assert_eq!(names, ["d3.js", "scale.ts", "funnel.ts"]);
        assert!(scripts[2].code.contains("\"crm-file://scale.ts\""));

        for name in [
            "https://cdn.test/d3.js",
            "d3",
            "./missing.js",
            "../scale.ts",
            "data:text/javascript,1",
        ] {
            for code in [
                format!("import \"{name}\";"),
                format!("export * from \"{name}\";"),
                format!("import(\"{name}\");"),
            ] {
                let reason = Reason::CodeImportUnknown {
                    line: 1,
                    name: name.to_owned(),
                };
                assert_eq!(refused(&code), reason, "{code}");
            }
        }
        assert_eq!(
            refused("\nimport(\"./\" + 1)"),
            Reason::CodeImportComputed { line: 2 }
        );
        let circle = compiled(&[
            (
                "funnel.ts",
                "import \"./a\"; import { widget } from \"crm\"; widget(() => {})",
            ),
            ("a.ts", "\nimport \"./funnel\""),
        ]);
        let problem = Problem {
            file: "a.ts".to_owned(),
            reason: Reason::CodeCircle {
                line: 2,
                name: "funnel.ts".to_owned(),
            },
        };
        assert_eq!(circle.unwrap_err(), problem);
    }
}
