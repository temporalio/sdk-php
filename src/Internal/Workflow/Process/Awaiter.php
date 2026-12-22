<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Internal\Workflow\Process;

use React\Promise\PromiseInterface;
use Temporal\Exception\InvalidSuspendException;
use Temporal\Internal\Declaration\Dispatcher\Dispatcher;
use Temporal\Internal\Transport\Request\Panic;
use Temporal\Internal\Workflow\WorkflowContext;
use Temporal\Worker\FeatureFlags;
use Temporal\Workflow;

/**
 * @internal
 * @psalm-internal Temporal
 */
final class Awaiter
{
    private const CALLBACK_SEARCH_DEPTH = 8;
    private const ERROR_FORWARDING_CLASSES = [self::class, Dispatcher::class];
    private const FILE_INCLUSION_FUNCTIONS = ['include', 'include_once', 'require', 'require_once', 'eval'];

    /** @var \WeakMap<\Fiber, true>|null */
    private static ?\WeakMap $managedFibers = null;

    /** @var list<int|null> */
    private static array $running = [];

    /** @var list<int|null> */
    private static array $cancelling = [];

    /** @var \WeakMap<\Fiber, int>|null */
    private static ?\WeakMap $suspensions = null;

    /** @var \WeakMap<\Fiber, list<\Closure>>|null */
    private static ?\WeakMap $errorHandlers = null;

    /** @var \WeakMap<\Closure, bool>|null */
    private static ?\WeakMap $staleErrorHandlers = null;

    /** @var \WeakMap<\Closure, mixed>|null */
    private static ?\WeakMap $previousErrorHandlers = null;

    private function __construct() {}

    /**
     * @template T
     * @param PromiseInterface<T> $promise
     * @return T
     */
    public static function await(PromiseInterface $promise): mixed
    {
        self::assertManagedFiber();

        if (\in_array(\end(self::$running), self::$cancelling, true)) {
            throw new InvalidSuspendException(
                'Temporal workflow APIs that suspend execution cannot be called inside an onCancel handler. '
                . 'Start the cleanup that must wait with Workflow::asyncDetached().',
            );
        }

        $context = Workflow::getCurrentContext();

        try {
            /** @var T $result */
            $result = \Fiber::suspend(new FiberSuspension($promise));
            return $result;
        } finally {
            if (FeatureFlags::$isolateScopeContexts) {
                Workflow::setCurrentContext($context);
            }
        }
    }

    public static function keepsBodyError(int $suspensionsAtStart): bool
    {
        $fiber = \Fiber::getCurrent();
        if ($fiber === null || !self::isManaged() || \end(self::$running) !== \spl_object_id($fiber)) {
            return false;
        }

        return FeatureFlags::$keepHandlerBodyErrors || self::suspensionCount() !== $suspensionsAtStart;
    }

    public static function suspensionCount(): int
    {
        $fiber = \Fiber::getCurrent();
        if ($fiber === null || self::$suspensions === null || !isset(self::$suspensions[$fiber])) {
            return 0;
        }

        return (int) self::$suspensions[$fiber];
    }

    public static function assertManaged(): void
    {
        self::assertManagedFiber();

        if (self::isInsidePromiseCallback()) {
            $error = new InvalidSuspendException(
                'Temporal workflow APIs that suspend execution cannot be called inside a promise callback. '
                . 'Use an API that returns a promise, for example an *Async method, '
                . 'or start the code that must wait with Workflow::async().',
            );
            $context = Workflow::getCurrentContext();

            if ($context instanceof WorkflowContext) {
                $context->request(new Panic($error), false, false);
            }

            throw $error;
        }
    }

    public static function isManaged(): bool
    {
        $fiber = \Fiber::getCurrent();

        return $fiber !== null && self::$managedFibers !== null && isset(self::$managedFibers[$fiber]);
    }

    public static function enter(?\Fiber $fiber): void
    {
        self::$running[] = $fiber === null ? null : \spl_object_id($fiber);
    }

    public static function leave(): void
    {
        \array_pop(self::$running);
    }

    public static function enterCancelHandlers(): void
    {
        $fiber = \Fiber::getCurrent();
        self::$cancelling[] = $fiber === null ? null : \spl_object_id($fiber);
    }

    public static function leaveCancelHandlers(): void
    {
        \array_pop(self::$cancelling);
    }

    public static function register(\Fiber $fiber): void
    {
        if (self::$managedFibers === null) {
            /** @var \WeakMap<\Fiber, true> $fibers */
            $fibers = new \WeakMap();
            self::$managedFibers = $fibers;
        }

        self::$managedFibers[$fiber] = true;
    }

    public static function unregister(\Fiber $fiber): void
    {
        if (self::$managedFibers !== null) {
            unset(self::$managedFibers[$fiber]);
        }
    }

    public static function countSuspension(\Fiber $fiber): void
    {
        if (self::$suspensions === null) {
            /** @var \WeakMap<\Fiber, int> $suspensions */
            $suspensions = new \WeakMap();
            self::$suspensions = $suspensions;
        }

        self::$suspensions[$fiber] = (isset(self::$suspensions[$fiber]) ? (int) self::$suspensions[$fiber] : 0) + 1;

        if (self::$errorHandlers !== null && isset(self::$errorHandlers[$fiber])) {
            /** @var list<\Closure> $handlers */
            $handlers = self::$errorHandlers[$fiber] ?? [];
            unset(self::$errorHandlers[$fiber]);
            foreach ($handlers as $handler) {
                self::markErrorHandlerStale($handler);
            }
        }

        self::popStaleErrorHandlers();
    }

    public static function isStaleErrorHandler(\Closure $handler): bool
    {
        return self::$staleErrorHandlers !== null && isset(self::$staleErrorHandlers[$handler]);
    }

    public static function popStaleErrorHandlers(): void
    {
        $stale = self::$staleErrorHandlers;
        if ($stale === null || \count($stale) === 0) {
            return;
        }

        while (($handler = self::currentErrorHandler()) instanceof \Closure && ($stale[$handler] ?? false)) {
            \restore_error_handler();
            if (self::currentErrorHandler() !== (self::$previousErrorHandlers[$handler] ?? null)) {
                \set_error_handler($handler);
                return;
            }

            $stale[$handler] = false;
        }
    }

    public static function forwardError(mixed $handler, int $type, string $message, string $file, int $line): bool
    {
        if ($handler === null) {
            return false;
        }

        $closure = $handler instanceof \Closure ? $handler : \Closure::bind(
            static fn(): \Closure => \Closure::fromCallable($handler),
            null,
            self::errorScope(),
        )?->__invoke();

        return $closure !== null && (new \ReflectionFunction($closure))->invoke($type, $message, $file, $line) !== false;
    }

    public static function setErrorHandlerUntilSuspension(\Closure $handler, mixed $previous): void
    {
        \set_error_handler($handler);

        $fiber = \Fiber::getCurrent();
        if ($fiber === null || !self::isManaged()) {
            return;
        }

        if (self::$errorHandlers === null) {
            /** @var \WeakMap<\Fiber, list<\Closure>> $handlers */
            $handlers = new \WeakMap();
            self::$errorHandlers = $handlers;
        }

        /** @var list<\Closure> $handlers */
        $handlers = self::$errorHandlers[$fiber] ?? [];
        $handlers[] = $handler;
        self::$errorHandlers[$fiber] = $handlers;

        if (self::$previousErrorHandlers === null) {
            /** @var \WeakMap<\Closure, mixed> $previousHandlers */
            $previousHandlers = new \WeakMap();
            self::$previousErrorHandlers = $previousHandlers;
        }

        self::$previousErrorHandlers[$handler] = $previous;
    }

    public static function restoreErrorHandlerBeforeSuspension(): void
    {
        $fiber = \Fiber::getCurrent();
        if ($fiber === null || !self::isManaged()) {
            \restore_error_handler();
            return;
        }

        if (self::$errorHandlers === null || !isset(self::$errorHandlers[$fiber])) {
            self::popStaleErrorHandlers();
            return;
        }

        /** @var list<\Closure> $handlers */
        $handlers = self::$errorHandlers[$fiber] ?? [];
        \array_pop($handlers);
        if ($handlers === []) {
            unset(self::$errorHandlers[$fiber]);
        } else {
            self::$errorHandlers[$fiber] = $handlers;
        }

        \restore_error_handler();
    }

    public static function currentErrorHandler(): mixed
    {
        $handler = \set_error_handler(null);
        \restore_error_handler();

        return $handler;
    }

    private static function errorScope(): ?string
    {
        foreach (\array_slice(\debug_backtrace(\DEBUG_BACKTRACE_IGNORE_ARGS), 3) as $frame) {
            $class = $frame['class'] ?? null;
            if ($class === null) {
                if (\in_array($frame['function'], self::FILE_INCLUSION_FUNCTIONS, true)
                    || \function_exists($frame['function']) && (new \ReflectionFunction($frame['function']))->isInternal()) {
                    continue;
                }

                return null;
            }

            if ($class === \Closure::class && \str_contains($frame['function'], '{closure')) {
                return null;
            }

            if (!\in_array($class, self::ERROR_FORWARDING_CLASSES, true) && !(new \ReflectionClass($class))->isInternal()) {
                return $class;
            }
        }

        return null;
    }

    private static function markErrorHandlerStale(\Closure $handler): void
    {
        if (self::$staleErrorHandlers === null) {
            /** @var \WeakMap<\Closure, bool> $handlers */
            $handlers = new \WeakMap();
            self::$staleErrorHandlers = $handlers;
        }

        self::$staleErrorHandlers[$handler] = true;
    }

    private static function assertManagedFiber(): void
    {
        $context = Workflow::getCurrentContext();
        $fiber = \Fiber::getCurrent();

        if ($fiber === null || !self::isManaged() || \end(self::$running) !== \spl_object_id($fiber)) {
            if ($context instanceof WorkflowContext) {
                $context->assertWritable();
            }

            throw new InvalidSuspendException(
                'Temporal workflow APIs that suspend execution can only be called inside a managed workflow Fiber. '
                . 'This one was called from a promise callback or another unmanaged context.',
            );
        }

        if ($context instanceof WorkflowContext) {
            $context->assertOutsideReadOnlyCallback();
        }
    }

    private static function isInsidePromiseCallback(): bool
    {
        foreach (\debug_backtrace(\DEBUG_BACKTRACE_IGNORE_ARGS, self::CALLBACK_SEARCH_DEPTH) as $frame) {
            $class = $frame['class'] ?? '';

            if ($class === \Fiber::class) {
                return false;
            }

            if (\str_starts_with($class, 'React\\Promise\\')) {
                return true;
            }
        }

        return false;
    }
}
