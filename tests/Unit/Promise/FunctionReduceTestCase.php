<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Promise;

use Exception;
use React\Promise\Deferred;
use Temporal\Promise;

/**
 * Got from reactphp/promise and modified
 * @license MIT
 * @link https://github.com/reactphp/promise/blob/f913fb8cceba1e6644b7b90c4bfb678ed8a3ef38/tests/FunctionReduceTest.php
 */
final class FunctionReduceTestCase extends BaseFunction
{
    #[\Testo\Test]
    public function testReduceValuesWithoutInitialValue(): void
    {
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times(1)->with(\JMac\Testing\Matching\Argument::same(6), \JMac\Testing\Matching\Argument::remaining());

        Promise::reduce(
            [1, 2, 3],
            $this->plus()
        )->then($mock);
    }

    #[\Testo\Test]
    public function testReduceValuesWithInitialValue(): void
    {
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times(1)->with(\JMac\Testing\Matching\Argument::same(7), \JMac\Testing\Matching\Argument::remaining());

        Promise::reduce(
            [1, 2, 3],
            $this->plus(),
            1
        )->then($mock);
    }

    #[\Testo\Test]
    public function testReduceValuesWithInitialPromise(): void
    {
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times(1)->with(\JMac\Testing\Matching\Argument::same(7), \JMac\Testing\Matching\Argument::remaining());

        Promise::reduce(
            [1, 2, 3],
            $this->plus(),
            Promise::resolve(1)
        )->then($mock);
    }

    #[\Testo\Test]
    public function testReducePromisedValuesWithoutInitialValue(): void
    {
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times(1)->with(\JMac\Testing\Matching\Argument::same(6), \JMac\Testing\Matching\Argument::remaining());

        Promise::reduce(
            [Promise::resolve(1), Promise::resolve(2), Promise::resolve(3)],
            $this->plus()
        )->then($mock);
    }

    #[\Testo\Test]
    public function testReducePromisedValuesWithInitialValue(): void
    {
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times(1)->with(\JMac\Testing\Matching\Argument::same(7), \JMac\Testing\Matching\Argument::remaining());

        Promise::reduce(
            [Promise::resolve(1), Promise::resolve(2), Promise::resolve(3)],
            $this->plus(),
            1
        )->then($mock);
    }

    #[\Testo\Test]
    public function testReducePromisedValuesWithInitialPromise(): void
    {
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times(1)->with(\JMac\Testing\Matching\Argument::same(7), \JMac\Testing\Matching\Argument::remaining());

        Promise::reduce(
            [Promise::resolve(1), Promise::resolve(2), Promise::resolve(3)],
            $this->plus(),
            Promise::resolve(1)
        )->then($mock);
    }

    #[\Testo\Test]
    public function testReduceEmptyInputWithInitialValue(): void
    {
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times(1)->with(\JMac\Testing\Matching\Argument::same(1), \JMac\Testing\Matching\Argument::remaining());

        Promise::reduce(
            [],
            $this->plus(),
            1
        )->then($mock);
    }

    #[\Testo\Test]
    public function testReduceEmptyInputWithInitialPromise(): void
    {
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times(1)->with(\JMac\Testing\Matching\Argument::same(1), \JMac\Testing\Matching\Argument::remaining());

        Promise::reduce(
            [],
            $this->plus(),
            Promise::resolve(1)
        )->then($mock);
    }

    #[\Testo\Test]
    public function testRejectWhenInputContainsRejection(): void
    {
        $e = new Exception();
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times(1)->with(\JMac\Testing\Matching\Argument::same($e), \JMac\Testing\Matching\Argument::remaining());

        Promise::reduce(
            [Promise::resolve(1), Promise::reject($e), Promise::resolve(3)],
            $this->plus(),
            Promise::resolve(1)
        )->then($this->expectCallableNever(), $mock);
    }

    #[\Testo\Test]
    public function testResolveWithNullWhenInputIsEmptyAndNoInitialValueOrPromiseProvided(): void
    {
        // Note: this is different from when.js's behavior!
        // In when.Promise::reduce(), this rejects with a TypeError exception (following
        // JavaScript's [].reduce behavior.
        // We're following PHP's array_reduce behavior and resolve with NULL.
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times(1)->with(\JMac\Testing\Matching\Argument::same(null), \JMac\Testing\Matching\Argument::remaining());

        Promise::reduce(
            [],
            $this->plus()
        )->then($mock);
    }

    #[\Testo\Test]
    public function testAllowSparseArrayInputWithoutInitialValue(): void
    {
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times(1)->with(\JMac\Testing\Matching\Argument::same(3), \JMac\Testing\Matching\Argument::remaining());

        Promise::reduce(
            [null, null, 1, null, 1, 1],
            $this->plus()
        )->then($mock);
    }

    #[\Testo\Test]
    public function testAllowSparseArrayInputWithInitialValue(): void
    {
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times(1)->with(\JMac\Testing\Matching\Argument::same(4), \JMac\Testing\Matching\Argument::remaining());

        Promise::reduce(
            [null, null, 1, null, 1, 1],
            $this->plus(),
            1
        )->then($mock);
    }

    #[\Testo\Test]
    public function testReduceInInputOrder(): void
    {
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times(1)->with(\JMac\Testing\Matching\Argument::same('123'), \JMac\Testing\Matching\Argument::remaining());

        Promise::reduce(
            [1, 2, 3],
            $this->append(),
            ''
        )->then($mock);
    }

    #[\Testo\Test]
    public function testProvideCorrectBasisValue(): void
    {
        $insertIntoArray = function ($arr, $val, $i) {
            $arr[$i] = $val;

            return $arr;
        };

        $d1 = new Deferred();
        $d2 = new Deferred();
        $d3 = new Deferred();

        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times(1)->with(\JMac\Testing\Matching\Argument::same([1, 2, 3]), \JMac\Testing\Matching\Argument::remaining());

        Promise::reduce(
            [$d1->promise(), $d2->promise(), $d3->promise()],
            $insertIntoArray,
            []
        )->then($mock);

        $d3->resolve(3);
        $d1->resolve(1);
        $d2->resolve(2);
    }

    #[\Testo\Test]
    public function testRejectWhenInputPromiseRejects(): void
    {
        $e = new Exception();
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times(1)->with(\JMac\Testing\Matching\Argument::same($e), \JMac\Testing\Matching\Argument::remaining());

        Promise::reduce(
            [Promise::reject($e)],
            $this->plus(),
            1
        )->then($this->expectCallableNever(), $mock);
    }

    #[\Testo\Test]
    public function testCancelInputPromise(): void
    {
        $mock = $this->creteCancellableMock();
        $mock->expects('cancel')->times(1);

        Promise::reduce(
            [$mock],
            $this->plus(),
            1
        )->cancel();
    }

    #[\Testo\Test]
    public function testCancelInputArrayPromises(): void
    {
        $mock1 = $this->creteCancellableMock();
        $mock1->expects('cancel')->times(1);

        $mock2 = $this->creteCancellableMock();
        $mock2->expects('cancel')->times(1);

        Promise::reduce(
            [$mock1, $mock2],
            $this->plus(),
            1
        )->cancel();
    }

    protected function plus(): callable
    {
        return static fn($sum, $val) => $sum + $val;
    }

    protected function append(): callable
    {
        return static fn($sum, $val) => $sum . $val;
    }
}
