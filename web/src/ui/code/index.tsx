import { lazy, Suspense } from "react";
import { LoadFailure, Loading } from "../controls.tsx";
import type { CodeEditorProps } from "./CodeEditor.tsx";

export type { Proposal, Proposals } from "./CodeEditor.tsx";

/** It only comes when someone looks at code. */
const Editor = lazy(() =>
  import("./CodeEditor.tsx").catch((error: unknown) => ({
    default: () => <LoadFailure error={error} retry={() => location.reload()} />,
  })),
);

export const Code = (props: CodeEditorProps) => (
  <Suspense fallback={<Loading />}>
    <Editor {...props} />
  </Suspense>
);
