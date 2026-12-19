import type { AsyncMethod, MethodContext } from "./method.ts";

/**
 * Passes whatever an async method throws through a translation, which returns
 * the error to throw instead, or the same error to leave it as it is.
 */
export function rethrow(translate: (error: unknown) => unknown) {
  return function <This, Args extends unknown[], Return>(
    method: AsyncMethod<This, Args, Return>,
    _context: MethodContext<This, Args, Promise<Return>>,
  ): AsyncMethod<This, Args, Return> {
    return async function (this: This, ...args: Args): Promise<Return> {
      try {
        return await method.apply(this, args);
      } catch (error) {
        throw translate(error);
      }
    };
  };
}
