<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal;

use React\Promise\Exception\LengthException;
use React\Promise\PromiseInterface;
use Temporal\Internal\Promise\CancellationQueue;
use Temporal\Internal\Promise\Reasons;
use Temporal\Internal\Promise\RejectedValue;
use Temporal\Internal\Promise\WorkflowPromise;
use Temporal\Internal\Support\Facade;
use Temporal\Internal\Workflow\ScopeContext;

use function React\Promise\reject;
use function React\Promise\resolve;

/**
 * @psalm-type PromiseMapCallback = callable(mixed $value): mixed
 * @psalm-type PromiseReduceCallback = callable(mixed $value): mixed
 */
final class Promise
{
    /**
     * Returns a promise that resolves when all items in `$promises` have resolved.
     *
     * The returned promise's resolution value will be an array containing
     * the resolution values of each item in `$promises`.
     *
     * @param iterable<int, PromiseInterface|mixed> $promises
     */
    public static function all(iterable $promises): PromiseInterface
    {
        return WorkflowPromise::of(self::mapAll($promises, static fn(mixed $val): mixed => $val));
    }

    /**
     * Returns a promise that resolves when any item in `$promises` resolves.
     *
     * The returned promise's resolution value will be the resolution value of
     * the triggering item. If **all** items in `$promises` are rejected, the
     * returned promise will reject with an array of all rejection reasons.
     *
     * If `$promises` is empty, the returned promise will reject with a
     * {@see LengthException}.
     *
     * @param iterable<int, PromiseInterface|mixed> $promises
     */
    public static function any(iterable $promises): PromiseInterface
    {
        return WorkflowPromise::of(
            self::settleSome([...$promises], 1)->then(static fn(array $values): mixed => \array_shift($values)),
        );
    }

    /**
     * Returns a promise that resolves when `$count` items in `$promises` resolve.
     *
     * The returned promise's resolution value will be an array of length `$count`
     * containing the resolution values of the triggering items.
     *
     * If it becomes impossible for `$count` items to resolve (i.e., when
     * `(count($promises) - $count) + 1` items reject), the returned promise will
     * reject with an iterable exception of `(count($promises) - $howMany) + 1`
     * rejection reasons.
     *
     * If `$promises` contains fewer items than `$count`, the returned promise will
     * reject with a {@see LengthException}.
     *
     * @param iterable<int, PromiseInterface|mixed> $promises
     */
    public static function some(iterable $promises, int $count): PromiseInterface
    {
        return WorkflowPromise::of(self::settleSome($promises, $count));
    }

    /**
     * Applies a callback function to each item in `$promises`.
     *
     * This function behaves like `array_map()`, but it can handle input containing
     * promises and/or values, and the `$callback` may return either a value or a promise.
     *
     * The `$callback` function receives each item as an argument, where the item is
     * a fully resolved value of a promise or a value in `$promises`.
     *
     * @param iterable<int, PromiseInterface|mixed> $promises
     * @psalm-param PromiseMapCallback $map
     */
    public static function map(iterable $promises, callable $map): PromiseInterface
    {
        return WorkflowPromise::of(self::mapAll($promises, WorkflowPromise::onValue($map)));
    }

    /**
     * Applies a callback function to each item in `$promises`, reducing them to a single value.
     *
     * This function behaves like `array_reduce()`, but it can handle input containing
     * promises and/or values. The `$reduce` callback may return either a value or a promise,
     * and `$initial` may be a promise or a value for the starting value.
     *
     * @param iterable<int, PromiseInterface|mixed> $promises
     * @param callable(mixed $current, mixed $carry, int $current, positive-int $items): mixed $reduce
     * @psalm-param PromiseReduceCallback $reduce
     */
    public static function reduce(iterable $promises, callable $reduce, mixed $initial = null): PromiseInterface
    {
        $reduce = WorkflowPromise::callback($reduce);
        $cancellationQueue = new CancellationQueue();
        $cancellationQueue->enqueue($promises);

        $promise = new \React\Promise\Promise(
            static function (callable $resolve, callable $reject) use ($promises, $reduce, $initial, $cancellationQueue): void {
                resolve(self::collect($promises))
                    ->then(
                        static function (iterable $array) use (
                            $reduce,
                            $initial,
                            $cancellationQueue,
                            $resolve,
                            $reject,
                        ): void {
                            if (!\is_array($array)) {
                                $array = [];
                            }

                            $total = \count($array);
                            $i = 0;

                            // Wrap the supplied $reduce with one that handles promises and then
                            // delegates to the supplied.
                            $wrappedReduceFunc = static function (PromiseInterface $current, mixed $val) use (
                                $reduce,
                                $cancellationQueue,
                                $total,
                                &$i
                            ): PromiseInterface {
                                $cancellationQueue->enqueue($val);

                                return $current
                                    ->then(static function (mixed $c) use ($reduce, $total, &$i, $val): PromiseInterface {
                                        return resolve(WorkflowPromise::raw($val))
                                            ->then(static function (mixed $value) use ($reduce, $total, &$i, $c): mixed {
                                                return $reduce($c, $value, $i++, $total);
                                            });
                                    });
                            };

                            $cancellationQueue->enqueue($initial);

                            \array_reduce($array, $wrappedReduceFunc, resolve(WorkflowPromise::raw($initial)))
                                ->then($resolve, $reject);
                        },
                        $reject,
                    );
            },
            $cancellationQueue,
        );

        $context = Facade::getCurrentContext();
        if ($context instanceof ScopeContext) {
            $context->own($promise);
        }

        return WorkflowPromise::of($promise);
    }

    /**
     * Creates a fulfilled promise for the supplied `$promiseOrValue`.
     *
     * If `$promiseOrValue` is a value, it will be the resolution value of the
     * returned promise.
     *
     * If `$promiseOrValue` is a thenable (any object that provides a `then()` method),
     * a trusted promise that follows the state of the thenable is returned.
     *
     * If `$promiseOrValue` is a promise, it will be returned as is.
     *
     * @template T
     * @param PromiseInterface<T>|T $promiseOrValue
     * @return PromiseInterface<T>
     */
    public static function resolve(mixed $promiseOrValue = null): PromiseInterface
    {
        return WorkflowPromise::of(resolve($promiseOrValue));
    }

    /**
     * Creates a rejected promise for the supplied `$promiseOrValue`.
     *
     * If `$reason` is not a `\Throwable`, the returned promise will be
     * fulfilled with that value instead.
     *
     * @param \Throwable $reason
     * @return PromiseInterface<never>
     */
    public static function reject(mixed $reason): PromiseInterface
    {
        return WorkflowPromise::of(reject($reason instanceof \Throwable ? $reason : new RejectedValue($reason)));
    }

    /**
     * Initiates a competitive race that allows one winner. Returns a promise which is
     * resolved in the same way the first settled promise resolves.
     *
     * The returned promise will become **infinitely pending** if  `$promisesOrValues`
     * contains 0 items.
     *
     * @template T
     * @param iterable<PromiseInterface<T>|T> $promisesOrValues
     * @return PromiseInterface<T>
     */
    public static function race(iterable $promisesOrValues): PromiseInterface
    {
        $promisesOrValues = [...$promisesOrValues];
        $cancellationQueue = new CancellationQueue();

        /** @var PromiseInterface<T> $race */
        $race = new \React\Promise\Promise(
            /**
             * @param callable(mixed): void $resolve
             * @param callable(\Throwable): void $reject
             */
            static function (callable $resolve, callable $reject) use ($promisesOrValues, $cancellationQueue): void {
                foreach ($promisesOrValues as $promiseOrValue) {
                    $cancellationQueue->enqueue($promiseOrValue);
                    resolve(WorkflowPromise::raw($promiseOrValue))->then($resolve, $reject);
                }
            },
            $cancellationQueue,
        );

        return WorkflowPromise::of($race);
    }

    private static function settleSome(iterable $promises, int $count): PromiseInterface
    {
        $cancellationQueue = new CancellationQueue();
        $cancellationQueue->enqueue($promises);

        return new \React\Promise\Promise(
            static function (callable $resolve, callable $reject) use ($promises, $count, $cancellationQueue): void {
                resolve(self::collect($promises))->then(
                    static function (iterable $array) use ($count, $cancellationQueue, $resolve, $reject): void {
                        if (!\is_array($array) || $count < 1) {
                            $resolve([]);
                            return;
                        }

                        $len = \count($array);

                        if ($len < $count) {
                            $reject(new LengthException(
                                \sprintf(
                                    'Input array must contain at least %d item%s but contains only %s item%s.',
                                    $count,
                                    $count === 1 ? '' : 's',
                                    $len,
                                    $len === 1 ? '' : 's',
                                ),
                            ));
                            return;
                        }

                        $toResolve = $count;
                        $toReject = ($len - $toResolve) + 1;
                        $values = [];
                        $reasons = [];

                        foreach ($array as $i => $promiseOrValue) {
                            $fulfiller = static function (mixed $val) use ($i, &$values, &$toResolve, $toReject, $resolve): void {
                                if ($toResolve < 1 || $toReject < 1) {
                                    return;
                                }

                                $values[$i] = $val;

                                if (--$toResolve === 0) {
                                    $resolve($values);
                                }
                            };

                            $rejecter = static function (\Throwable $reason) use ($i, &$reasons, &$toReject, $toResolve, $reject): void {
                                if ($toResolve < 1 || $toReject < 1) {
                                    return;
                                }

                                $reasons[$i] = $reason;

                                if (--$toReject === 0) {
                                    $reject(new Reasons($reasons));
                                }
                            };

                            $cancellationQueue->enqueue($promiseOrValue);

                            resolve(WorkflowPromise::raw($promiseOrValue))->then($fulfiller, $rejecter);
                        }
                    },
                    $reject,
                );
            },
            $cancellationQueue,
        );
    }

    private static function mapAll(iterable $promises, callable $map): PromiseInterface
    {
        $cancellationQueue = new CancellationQueue();
        $cancellationQueue->enqueue($promises);

        return new \React\Promise\Promise(
            static function (callable $resolve, callable $reject) use ($promises, $map, $cancellationQueue): void {
                resolve(self::collect($promises))
                    ->then(static function (iterable $array) use ($map, $cancellationQueue, $resolve, $reject): void {
                        if (!\is_array($array) || !$array) {
                            $resolve([]);
                            return;
                        }

                        $toResolve = \count($array);
                        $values = [];

                        foreach ($array as $i => $promiseOrValue) {
                            $cancellationQueue->enqueue($promiseOrValue);
                            $values[$i] = null;

                            resolve(WorkflowPromise::raw($promiseOrValue))
                                ->then($map)
                                ->then(
                                    static function (mixed $mapped) use ($i, &$values, &$toResolve, $resolve): void {
                                        $values[$i] = $mapped;

                                        if (--$toResolve === 0) {
                                            $resolve($values);
                                        }
                                    },
                                    $reject,
                                );
                        }
                    }, $reject);
            },
            $cancellationQueue,
        );
    }

    /**
     * @param iterable<array-key, mixed> $promises
     */
    private static function collect(iterable $promises): array
    {
        return \is_array($promises) ? $promises : [...$promises];
    }
}
