/** Zero if it is not a whole number: the server then says what it expects. */
export const whole = (typed: string) => (/^\d{1,9}$/.test(typed.trim()) ? Number(typed) : 0);
