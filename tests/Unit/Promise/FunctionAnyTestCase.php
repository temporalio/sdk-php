<?php

declare(strict_types=1);

namespace Promise;

use React\Promise\Deferred;
use React\Promise\Exception\LengthException;
use Temporal\Internal\Promise\Reasons;
use Temporal\Promise;
use Temporal\Tests\Unit\Promise\BaseFunction;

/**
 * Got from reactphp/promise and modified
 * @license MIT
 * @link https://github.com/reactphp/promise/blob/f913fb8cceba1e6644b7b90c4bfb678ed8a3ef38/tests/FunctionAnyTest.php
 */
final class FunctionAnyTestCase extends BaseFunction
{
    #[\Testo\Test]
    public function testRejectWithLengthExceptionWithEmptyInputArray(): void
    {
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times(1)->with(\JMac\Testing\Matching\Argument::satisfies(function ($exception) {
            return $exception instanceof LengthException &&
                'Input array must contain at least 1 item but contains only 0 items.' === $exception->getMessage();
        }), \JMac\Testing\Matching\Argument::remaining());

        Promise::any([])
            ->then($this->expectCallableNever(), $mock);
    }

    #[\Testo\Test]
    public function testResolveWithAnInputValue(): void
    {
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times(1)->with(\JMac\Testing\Matching\Argument::same(1), \JMac\Testing\Matching\Argument::remaining());

        Promise::any([1, 2, 3])
            ->then($mock);
    }

    #[\Testo\Test]
    public function testResolveWithAPromisedInputValue(): void
    {
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times(1)->with(\JMac\Testing\Matching\Argument::same(1), \JMac\Testing\Matching\Argument::remaining());

        Promise::any([Promise::resolve(1), Promise::resolve(2), Promise::resolve(3)])
            ->then($mock);
    }

    #[\Testo\Test]
    public function testRejectWithAllRejectedInputValuesIfAllInputsAreRejected(): void
    {
        $e1 = new \Exception();
        $e2 = new \Exception();
        $e3 = new \Exception();

        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times(1)->with(\JMac\Testing\Matching\Argument::satisfies(fn (Reasons $e): bool => \iterator_to_array($e) === [0 => $e1, 1 => $e2, 2 => $e3]), \JMac\Testing\Matching\Argument::remaining());

        Promise::any([Promise::reject($e1), Promise::reject($e2), Promise::reject($e3)])
            ->then($this->expectCallableNever(), $mock);
    }

    #[\Testo\Test]
    public function testResolveWhenFirstInputPromiseResolves(): void
    {
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times(1)->with(\JMac\Testing\Matching\Argument::same(1), \JMac\Testing\Matching\Argument::remaining());

        Promise::any([Promise::resolve(1), Promise::reject(new \Exception()), Promise::reject(new \Exception())])
            ->then($mock);
    }

    #[\Testo\Test]
    public function testNotRelyOnArryIndexesWhenUnwrappingToASingleResolutionValue(): void
    {
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times(1)->with(\JMac\Testing\Matching\Argument::same(2), \JMac\Testing\Matching\Argument::remaining());

        $d1 = new Deferred();
        $d2 = new Deferred();

        Promise::any(['abc' => $d1->promise(), 1 => $d2->promise()])
            ->then($mock);

        $d2->resolve(2);
        $d1->resolve(1);
    }

    #[\Testo\Test]
    public function testRejectWhenInputPromiseRejects(): void
    {
        $e = new \Exception();
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times(1)->with(\JMac\Testing\Matching\Argument::satisfies(fn (Reasons $reason): bool => \iterator_to_array($reason) === [$e]), \JMac\Testing\Matching\Argument::remaining());

        Promise::any([Promise::reject($e)])
            ->then($this->expectCallableNever(), $mock)
            ->then(null, fn(\Throwable $e) => null);
    }

    #[\Testo\Test]
    public function testCancelInputPromise(): void
    {
        $mock = $this->creteCancellableMock();
        $mock->expects('cancel')->times(1);

        Promise::any([$mock])->cancel();
    }

    #[\Testo\Test]
    public function testCancelInputArrayPromises(): void
    {
        $mock1 = $this->creteCancellableMock();
        $mock1->expects('cancel')->times(1);

        $mock2 = $this->creteCancellableMock();
        $mock2->expects('cancel')->times(1);

        Promise::any([$mock1, $mock2])->cancel();
    }

    #[\Testo\Test]
    public function testNotCancelOtherPendingInputArrayPromisesIfOnePromiseFulfills(): void
    {
        $e = new \Exception();
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->never();


        $deferred = new Deferred($mock);
        $deferred->resolve($e);

        $mock2 = $this->creteCancellableMock();
        $mock2->expects('cancel')->never();

        Promise::some([$deferred->promise(), $mock2], 1)->cancel();
    }
}
