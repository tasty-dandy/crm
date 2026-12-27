import { useMutation, type UseMutationOptions } from "@tanstack/react-query";
import { useRef } from "react";

/**
 * A change asked to the server, one at a time: a double click must not create
 * two companies. The state of a mutation is only updated a little later.
 */
export function useAction<Output, Input = void>(options: UseMutationOptions<Output, Error, Input>) {
  const running = useRef(false);
  const mutation = useMutation({
    ...options,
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
