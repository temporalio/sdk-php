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

namespace Psr\Log;

interface LoggerInterface
{
    public function emergency(string|\Stringable $message, array $context = []): void;

    public function alert(string|\Stringable $message, array $context = []): void;

    public function critical(string|\Stringable $message, array $context = []): void;

    public function error(string|\Stringable $message, array $context = []): void;

    public function warning(string|\Stringable $message, array $context = []): void;

    public function notice(string|\Stringable $message, array $context = []): void;

    public function info(string|\Stringable $message, array $context = []): void;

    public function debug(string|\Stringable $message, array $context = []): void;

    public function log($level, string|\Stringable $message, array $context = []): void;
}

class LogLevel
{
    const EMERGENCY = 'emergency';
    const ALERT = 'alert';
    const CRITICAL = 'critical';
    const ERROR = 'error';
    const WARNING = 'warning';
    const NOTICE = 'notice';
    const INFO = 'info';
    const DEBUG = 'debug';
}

trait LoggerTrait
{
    public function emergency(string|\Stringable $message, array $context = []): void
    {
        $this->log(LogLevel::EMERGENCY, $message, $context);
    }

    public function alert(string|\Stringable $message, array $context = []): void
    {
        $this->log(LogLevel::ALERT, $message, $context);
    }

    public function critical(string|\Stringable $message, array $context = []): void
    {
        $this->log(LogLevel::CRITICAL, $message, $context);
    }

    public function error(string|\Stringable $message, array $context = []): void
    {
        $this->log(LogLevel::ERROR, $message, $context);
    }

    public function warning(string|\Stringable $message, array $context = []): void
    {
        $this->log(LogLevel::WARNING, $message, $context);
    }

    public function notice(string|\Stringable $message, array $context = []): void
    {
        $this->log(LogLevel::NOTICE, $message, $context);
    }

    public function info(string|\Stringable $message, array $context = []): void
    {
        $this->log(LogLevel::INFO, $message, $context);
    }

    public function debug(string|\Stringable $message, array $context = []): void
    {
        $this->log(LogLevel::DEBUG, $message, $context);
    }

    abstract public function log($level, string|\Stringable $message, array $context = []): void;
}
