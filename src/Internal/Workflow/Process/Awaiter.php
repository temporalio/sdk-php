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
use Temporal\Internal\Promise\WorkflowPromise;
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
    private const READ_ONLY = -1;
    private const INLINE_CALLBACK = -2;
    private const CALLBACK_SEARCH_DEPTH = 16;
    private const LIBRARY_CALLBACK = 'Temporal workflow APIs that suspend execution cannot be called inside a callback '
        . 'of a React\Promise promise. Wrap the promise with Temporal\Promise::resolve($promise)->then(...), '
        . 'or start the code that must wait with Workflow::async() inside the callback.';
    private const ENABLE_BLOCKING_CALLBACKS = ' To call it inside a callback of a promise that the SDK returns, '
        . 'set Temporal\Worker\FeatureFlags::$allowBlockingPromiseCallbacks to true.';

    /** @var \WeakMap<\Fiber, true>|null */
    private static ?\WeakMap $managedFibers = null;

    /** @var list<int|null> */
    private static array $running = [];

    /** @var list<int|null> */
    private static array $cancelling = [];

    /** @var list<int> */
    private static array $cancellingDepths = [];

    /** @var \WeakMap<\Fiber, int>|null */
    private static ?\WeakMap $suspensions = null;

    /** @var \WeakMap<\Fiber, list<array{\Closure, mixed}>>|null */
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
        $promise = WorkflowPromise::unwrap($promise);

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

        if (self::isInsideLibraryCallback()) {
            self::panic(new InvalidSuspendException(
                FeatureFlags::$allowBlockingPromiseCallbacks
                    ? self::LIBRARY_CALLBACK
                    : self::LIBRARY_CALLBACK . self::ENABLE_BLOCKING_CALLBACKS,
            ));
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

    public static function enterReadOnly(): void
    {
        self::$running[] = self::READ_ONLY;
    }

    public static function enterInlineCallback(): void
    {
        self::$running[] = self::INLINE_CALLBACK;
    }

    public static function isReadOnly(): bool
    {
        return \end(self::$running) === self::READ_ONLY;
    }

    public static function forbidsCallbackFibers(): bool
    {
        if (self::$cancelling === [] || \end(self::$cancellingDepths) !== \count(self::$running)) {
            return false;
        }

        $fiber = \Fiber::getCurrent();

        return \end(self::$cancelling) === ($fiber === null ? null : \spl_object_id($fiber));
    }

    public static function leave(): void
    {
        \array_pop(self::$running);
    }

    public static function enterCancelHandlers(): void
    {
        $fiber = \Fiber::getCurrent();
        self::$cancelling[] = $fiber === null ? null : \spl_object_id($fiber);
        self::$cancellingDepths[] = \count(self::$running);
    }

    public static function leaveCancelHandlers(): void
    {
        \array_pop(self::$cancelling);
        \array_pop(self::$cancellingDepths);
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
            /** @var list<array{\Closure, mixed}> $handlers */
            $handlers = self::$errorHandlers[$fiber] ?? [];
            self::$errorHandlers[$fiber] = [];
            foreach ($handlers as [$handler, $previous]) {
                self::markErrorHandlerStale($handler, $previous);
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

    public static function setErrorHandlerUntilSuspension(\Closure $handler): mixed
    {
        $previous = \set_error_handler($handler);

        $fiber = \Fiber::getCurrent();
        if ($fiber === null || !self::isManaged()) {
            return $previous;
        }

        if (self::$errorHandlers === null) {
            /** @var \WeakMap<\Fiber, list<array{\Closure, mixed}>> $handlers */
            $handlers = new \WeakMap();
            self::$errorHandlers = $handlers;
        }

        if (!isset(self::$errorHandlers[$fiber])) {
            self::$errorHandlers[$fiber] = [];
        }

        /** @psalm-suppress InvalidArgument */
        self::$errorHandlers[$fiber][] = [$handler, $previous];

        return $previous;
    }

    public static function restoreErrorHandlerBeforeSuspension(): void
    {
        $fiber = \Fiber::getCurrent();
        if ($fiber === null || !self::isManaged()) {
            \restore_error_handler();
            return;
        }

        if (self::$errorHandlers === null || (self::$errorHandlers[$fiber] ?? []) === []) {
            self::popStaleErrorHandlers();
            return;
        }

        /** @psalm-suppress PossiblyNullArgument */
        \array_pop(self::$errorHandlers[$fiber]);
        \restore_error_handler();
    }

    public static function currentErrorHandler(): mixed
    {
        $handler = \set_error_handler(null);
        \restore_error_handler();

        return $handler;
    }

    private static function markErrorHandlerStale(\Closure $handler, mixed $previous): void
    {
        if (self::$staleErrorHandlers === null) {
            /** @var \WeakMap<\Closure, bool> $handlers */
            $handlers = new \WeakMap();
            self::$staleErrorHandlers = $handlers;
        }

        if (self::$previousErrorHandlers === null) {
            /** @var \WeakMap<\Closure, mixed> $previousHandlers */
            $previousHandlers = new \WeakMap();
            self::$previousErrorHandlers = $previousHandlers;
        }

        self::$staleErrorHandlers[$handler] = true;
        self::$previousErrorHandlers[$handler] = $previous;
    }

    private static function panic(InvalidSuspendException $error): never
    {
        $context = Workflow::getCurrentContext();

        if ($context instanceof WorkflowContext) {
            $context->request(new Panic($error), false, false);
        }

        throw $error;
    }

    private static function isInsideLibraryCallback(): bool
    {
        $frames = \debug_backtrace(\DEBUG_BACKTRACE_IGNORE_ARGS, self::CALLBACK_SEARCH_DEPTH);
        $found = self::findLibraryCallback($frames);

        if ($found === null && \count($frames) === self::CALLBACK_SEARCH_DEPTH) {
            $found = self::findLibraryCallback(\debug_backtrace(\DEBUG_BACKTRACE_IGNORE_ARGS));
        }

        return $found ?? false;
    }

    private static function findLibraryCallback(array $frames): ?bool
    {
        foreach ($frames as $frame) {
            $class = $frame['class'] ?? '';

            if ($class === \Fiber::class) {
                return false;
            }

            if (\str_starts_with($class, 'React\\Promise\\')) {
                return true;
            }
        }

        return null;
    }

    private static function assertManagedFiber(): void
    {
        if (\end(self::$running) === self::INLINE_CALLBACK) {
            self::panic(new InvalidSuspendException(
                'Temporal workflow APIs that suspend execution cannot be called inside a promise callback. '
                . 'Use an API that returns a promise, for example an *Async method, '
                . 'or start the code that must wait with Workflow::async().',
            ));
        }

        $context = Workflow::getCurrentContext();
        $fiber = \Fiber::getCurrent();

        if ($fiber === null || !self::isManaged() || \end(self::$running) !== \spl_object_id($fiber)) {
            if ($context instanceof WorkflowContext) {
                $context->assertWritable();
            }

            $message = 'Temporal workflow APIs that suspend execution can only be called inside a managed workflow '
                . 'Fiber. This one was called from a promise callback or another unmanaged context.';

            if (\end(self::$running) === self::READ_ONLY) {
                throw new InvalidSuspendException($message);
            }

            self::panic(new InvalidSuspendException(
                FeatureFlags::$allowBlockingPromiseCallbacks ? $message : $message . self::ENABLE_BLOCKING_CALLBACKS,
            ));
        }

        if (\in_array(\end(self::$running), self::$cancelling, true)) {
            self::panic(new InvalidSuspendException(
                'Temporal workflow APIs that suspend execution cannot be called inside an onCancel handler. '
                . 'Start the cleanup that must wait with Workflow::asyncDetached().',
            ));
        }

        if ($context instanceof WorkflowContext) {
            $context->assertOutsideReadOnlyCallback();
        }
    }
}
