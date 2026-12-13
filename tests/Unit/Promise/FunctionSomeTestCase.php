<?php

declare(strict_types=1);

namespace Promise;

use Exception;
use React\Promise\Deferred;
use React\Promise\Exception\LengthException;
use Temporal\Internal\Promise\Reasons;
use Temporal\Promise;
use Temporal\Tests\Unit\Promise\BaseFunction;

/**
 * Got from reactphp/promise and modified
 * @license MIT
 * @link https://github.com/reactphp/promise/blob/f913fb8cceba1e6644b7b90c4bfb678ed8a3ef38/tests/FunctionSomeTest.php
 */
final class FunctionSomeTestCase extends BaseFunction
{
    #[\Testo\Test]
    public function testRejectWithLengthExceptionWithEmptyInputArray(): void
    {
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times(1)->with(\JMac\Testing\Matching\Argument::satisfies(static function ($exception): bool {
            return $exception instanceof LengthException &&
                'Input array must contain at least 1 item but contains only 0 items.' === $exception->getMessage();
        }), \JMac\Testing\Matching\Argument::remaining());

        Promise::some([], 1)
            ->then($this->expectCallableNever(), $mock);
    }

    #[\Testo\Test]
    public function testRejectWithLengthExceptionWithInputArrayContainingNotEnoughItems(): void
    {
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times(1)->with(\JMac\Testing\Matching\Argument::satisfies(function ($exception) {
            return $exception instanceof LengthException &&
                'Input array must contain at least 4 items but contains only 3 items.' === $exception->getMessage();
        }), \JMac\Testing\Matching\Argument::remaining());

        Promise::some(
            [1, 2, 3],
            4
        )->then($this->expectCallableNever(), $mock);
    }

    #[\Testo\Test]
    public function testResolveValuesArray(): void
    {
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times(1)->with(\JMac\Testing\Matching\Argument::same([1, 2]), \JMac\Testing\Matching\Argument::remaining());

        Promise::some(
            [1, 2, 3],
            2
        )->then($mock);
    }

    #[\Testo\Test]
    public function testResolvePromisesArray(): void
    {
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times(1)->with(\JMac\Testing\Matching\Argument::same([1, 2]), \JMac\Testing\Matching\Argument::remaining());

        Promise::some(
            [Promise::resolve(1), Promise::resolve(2), Promise::resolve(3)],
            2
        )->then($mock);
    }

    #[\Testo\Test]
    public function testResolveSparseArrayInput(): void
    {
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times(1)->with(\JMac\Testing\Matching\Argument::same([null, 1]), \JMac\Testing\Matching\Argument::remaining());

        Promise::some(
            [null, 1, null, 2, 3],
            2
        )->then($mock);
    }

    #[\Testo\Test]
    public function testRejectIfAnyInputPromiseRejectsBeforeDesiredNumberOfInputsAreResolved(): void
    {
        $e = new Exception();
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times(1)->with(\JMac\Testing\Matching\Argument::satisfies(function (mixed $exception) use ($e) {
            return $exception instanceof Reasons &&
                \in_array($e, \iterator_to_array($exception));
        }), \JMac\Testing\Matching\Argument::remaining());

        Promise::some(
            [Promise::resolve(1), Promise::reject($e), Promise::reject($e)],
            2
        )->then($this->expectCallableNever(), $mock);
    }

    #[\Testo\Test]
    public function testResolveWithEmptyArrayIfHowManyIsLessThanOne(): void
    {
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times(1)->with(\JMac\Testing\Matching\Argument::same([]), \JMac\Testing\Matching\Argument::remaining());

        Promise::some(
            [1],
            0
        )->then($mock);
    }

    #[\Testo\Test]
    public function testCancelInputArrayPromises(): void
    {
        $mock1 = $this
            ->creteCancellableMock();
        $mock1->expects('cancel')->times(1);

        $mock2 = $this
            ->creteCancellableMock();
        $mock2->expects('cancel')->times(1);

        Promise::some([$mock1, $mock2], 1)->cancel();
    }

    #[\Testo\Test]
    public function testNotCancelOtherPendingInputArrayPromisesIfEnoughPromisesFulfill(): void
    {
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->never();

        $deferred = new Deferred($mock);
        $deferred->resolve(null);

        $mock2 = $this
            ->creteCancellableMock();
        $mock2->expects('cancel')->never();

        Promise::some([$deferred->promise(), $mock2], 1);
    }

    #[\Testo\Test]
    public function testNotCancelOtherPendingInputArrayPromisesIfEnoughPromisesReject(): void
    {
        $e = new Exception();
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->never();

        $deferred = new Deferred($mock);
        $deferred->reject($e);

        $mock2 = $this
            ->creteCancellableMock();
        $mock2->expects('cancel')->never();

        Promise::some([$deferred->promise(), $mock2], 2);
    }
}
