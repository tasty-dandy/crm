import { useEffect, useState } from "react";
import { Icon } from "../../ui/Icon.tsx";

/** Asks for the search once the typing pauses. */
export function SearchBox({
  label,
  value,
  onChange,
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
}) {
  const [text, setText] = useState(value);
  // Last search asked by this box: any other one comes from elsewhere.
  const [asked, setAsked] = useState(value);
  const [seen, setSeen] = useState(value);
  if (value !== seen) {
    setSeen(value);
    if (value !== asked) {
      setAsked(value);
      setText(value);
    }
  }
  useEffect(() => {
    const search = text.trim();
    if (search === asked) return;
    const timer = setTimeout(() => {
      setAsked(search);
      onChange(search);
    }, 300);
    return () => clearTimeout(timer);
    // Only what is typed starts the wait again.
    // oxlint-disable-next-line react/exhaustive-deps
  }, [text]);
  return (
    <div className="search">
      <Icon name="search" />
      <input
        type="search"
        aria-label={label}
        placeholder={label}
        value={text}
        onChange={(event) => setText(event.target.value)}
      />
    </div>
  );
}
