import { useMutation, type UseMutationOptions } from "@tanstack/react-query";
import { useEffect, useRef } from "react";

/**
 * A change asked to the server, one at a time: a double click must not create
 * two companies. The state of a mutation is only updated a little later.
 *
 * `onDone` comes after `onSuccess`, and only if the screen is still there: it
 * must not take back someone who has gone elsewhere in the meantime.
 */
export function useAction<Output, Input = void>({
  onDone,
  ...options
}: UseMutationOptions<Output, Error, Input> & { onDone?: (output: Output) => void }) {
  const running = useRef(false);
  const shown = useRef(false);
  useEffect(() => {
    shown.current = true;
    return () => {
      shown.current = false;
    };
  }, []);
  const mutation = useMutation({
    ...options,
    onSuccess: async (...args) => {
      await options.onSuccess?.(...args);
      if (shown.current) onDone?.(args[0]);
    },
    onSettled: (...args) => {
      running.current = false;
      return options.onSettled?.(...args);
    },
  });
  const mutate: typeof mutation.mutate = (...args) => {
    if (running.current) return;
    running.current = true;
    mutation.mutate(...args);
  };
  return { ...mutation, mutate };
}
