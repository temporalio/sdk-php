<?php

namespace React\Promise;

interface PromiseInterface
{
    public function then(?callable $onFulfilled = null, ?callable $onRejected = null): PromiseInterface;

    public function catch(callable $onRejected): PromiseInterface;

    public function finally(callable $onFulfilledOrRejected): PromiseInterface;

    public function cancel(): void;

    public function otherwise(callable $onRejected): PromiseInterface;

    public function always(callable $onFulfilledOrRejected): PromiseInterface;
}

final class Deferred
{
    public function __construct(?callable $canceller = null) {}

    public function promise(): PromiseInterface {}

    public function resolve(mixed $value): void {}

    public function reject(\Throwable $reason): void {}
}

namespace React\Promise\Exception;

class LengthException extends \LengthException {}

class CompositeException extends \Exception
{
    public function __construct(private readonly array $throwables, string $message = '', int $code = 0, ?\Throwable $previous = null) {}

    public function getThrowables(): array
    {
        return $this->throwables;
    }
}
