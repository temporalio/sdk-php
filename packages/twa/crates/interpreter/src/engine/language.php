<?php

interface Traversable {}
interface IteratorAggregate extends Traversable
{
    public function getIterator(): Traversable;
}
interface Iterator extends Traversable
{
    public function current(): mixed;
    public function next(): void;
    public function key(): mixed;
    public function valid(): bool;
    public function rewind(): void;
}
interface ArrayAccess
{
    public function offsetExists(mixed $offset): bool;
    public function offsetGet(mixed $offset): mixed;
    public function offsetSet(mixed $offset, mixed $value): void;
    public function offsetUnset(mixed $offset): void;
}
interface Serializable
{
    public function serialize();
    public function unserialize(string $data);
}
interface Countable
{
    public function count(): int;
}
interface Stringable
{
    public function __toString(): string;
}
interface UnitEnum
{
    #[Native] public static function cases(): array;
}
interface BackedEnum extends UnitEnum
{
    #[Native] public static function from($value): static;
    #[Native] public static function tryFrom($value): ?static;
}
interface Throwable extends Stringable
{
    public function getMessage(): string;
    public function getCode();
    public function getFile(): string;
    public function getLine(): int;
    public function getTrace(): array;
    public function getPrevious(): ?Throwable;
    public function getTraceAsString(): string;
}
class stdClass {}
#[Attribute(Attribute::TARGET_FUNCTION | Attribute::TARGET_METHOD | Attribute::TARGET_CLASS_CONSTANT)]
final class Deprecated
{
    public readonly ?string $message;
    public readonly ?string $since;
    public function __construct(?string $message = null, ?string $since = null)
    {
        $this->message = $message;
        $this->since = $since;
    }
}
#[Attribute(Attribute::TARGET_PARAMETER)]
final class SensitiveParameter
{
    public function __construct() {}
}
final class Closure
{
    private function __construct() {}
    #[Native] public static function bind(Closure $closure, ?object $newThis, object|string|null $newScope = 'static'): ?Closure {}
    #[Native] public function bindTo(?object $newThis, object|string|null $newScope = 'static'): ?Closure {}
    #[Native] public function call(object $newThis, mixed ...$args): mixed {}
    #[Native] public static function fromCallable($callback): Closure {}
}
final class Generator implements Iterator
{
    #[Native] public function rewind(): void {}
    #[Native] public function valid(): bool {}
    #[Native] public function current(): mixed {}
    #[Native] public function key(): mixed {}
    #[Native] public function next(): void {}
    #[Native] public function send(mixed $value): mixed {}
    #[Native] public function throw(Throwable $exception): mixed {}
    #[Native] public function getReturn(): mixed {}
}
class Exception implements Throwable
{
    protected $message = '';
    private string $string = '';
    protected $code = 0;
    protected string $file = '';
    protected int $line = 0;
    private array $trace = [];
    private ?Throwable $previous = null;
    private function __clone(): void {}
    #[Native] public function __construct(string $message = '', int $code = 0, ?Throwable $previous = null) {}
    public function __wakeup(): void {}
    final public function getMessage(): string { return $this->message; }
    final public function getCode() { return $this->code; }
    final public function getFile(): string { return $this->file; }
    final public function getLine(): int { return $this->line; }
    final public function getTrace(): array { return $this->trace; }
    final public function getPrevious(): ?Throwable { return $this->previous; }
    #[Native] final public function getTraceAsString(): string {}
    #[Native] public function __toString(): string {}
}
class ErrorException extends Exception
{
    protected int $severity = E_ERROR;
    #[Native] public function __construct(string $message = '', int $code = 0, int $severity = E_ERROR, ?string $filename = null, ?int $line = null, ?Throwable $previous = null) {}
    final public function getSeverity(): int { return $this->severity; }
}
class Error implements Throwable
{
    protected $message = '';
    private string $string = '';
    protected $code = 0;
    protected string $file = '';
    protected int $line;
    private array $trace = [];
    private ?Throwable $previous = null;
    private function __clone(): void {}
    #[Native] public function __construct(string $message = '', int $code = 0, ?Throwable $previous = null) {}
    public function __wakeup(): void {}
    final public function getMessage(): string { return $this->message; }
    final public function getCode() { return $this->code; }
    final public function getFile(): string { return $this->file; }
    final public function getLine(): int { return $this->line; }
    final public function getTrace(): array { return $this->trace; }
    final public function getPrevious(): ?Throwable { return $this->previous; }
    #[Native] final public function getTraceAsString(): string {}
    #[Native] public function __toString(): string {}
}
class CompileError extends Error {}
class ParseError extends CompileError {}
class TypeError extends Error {}
class ArgumentCountError extends TypeError {}
class ValueError extends Error {}
class ArithmeticError extends Error {}
class DivisionByZeroError extends ArithmeticError {}
class UnhandledMatchError extends Error {}
class RequestParseBodyException extends Exception {}
class ClosedGeneratorException extends Exception {}
class AssertionError extends Error {}
class LogicException extends Exception {}
class BadFunctionCallException extends LogicException {}
class BadMethodCallException extends BadFunctionCallException {}
class DomainException extends LogicException {}
class InvalidArgumentException extends LogicException {}
class LengthException extends LogicException {}
class OutOfRangeException extends LogicException {}
class RuntimeException extends Exception {}
class OutOfBoundsException extends RuntimeException {}
class OverflowException extends RuntimeException {}
class RangeException extends RuntimeException {}
class UnderflowException extends RuntimeException {}
class UnexpectedValueException extends RuntimeException {}
class JsonException extends Exception {}
#[Attribute(Attribute::TARGET_CLASS)]
final class Attribute
{
    const int TARGET_CLASS = 1;
    const int TARGET_FUNCTION = 2;
    const int TARGET_METHOD = 4;
    const int TARGET_PROPERTY = 8;
    const int TARGET_CLASS_CONSTANT = 16;
    const int TARGET_PARAMETER = 32;
    const int TARGET_ALL = 63;
    const int IS_REPEATABLE = 64;
    public int $flags;
    public function __construct(int $flags = Attribute::TARGET_ALL) { $this->flags = $flags; }
}
#[Attribute(Attribute::TARGET_METHOD)]
final class ReturnTypeWillChange
{
    public function __construct() {}
}
#[Attribute(Attribute::TARGET_CLASS)]
final class AllowDynamicProperties
{
    public function __construct() {}
}
#[Attribute(Attribute::TARGET_METHOD)]
final class Override
{
    public function __construct() {}
}
