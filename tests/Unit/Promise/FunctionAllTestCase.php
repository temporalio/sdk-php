<?php

declare(strict_types=1);

namespace Promise;

use React\Promise\Deferred;
use Temporal\Promise;
use Temporal\Tests\Unit\Promise\BaseFunction;

/**
 * Got from reactphp/promise and modified
 * @license MIT
 * @link https://github.com/reactphp/promise/blob/f913fb8cceba1e6644b7b90c4bfb678ed8a3ef38/tests/FunctionAllTest.php
 */
final class FunctionAllTestCase extends BaseFunction
{
    #[\Testo\Test]
    public function testResolveEmptyInput(): void
    {
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times(1)->with(\JMac\Testing\Matching\Argument::same([]), \JMac\Testing\Matching\Argument::remaining());

        Promise::all([])
            ->then($mock);
    }

    #[\Testo\Test]
    public function testResolveValuesArray(): void
    {
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times(1)->with(\JMac\Testing\Matching\Argument::same([1, 2, 3]), \JMac\Testing\Matching\Argument::remaining());

        Promise::all([1, 2, 3])
            ->then($mock);
    }

    #[\Testo\Test]
    public function testResolvePromisesArray(): void
    {
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times(1)->with(\JMac\Testing\Matching\Argument::same([1, 2, 3]), \JMac\Testing\Matching\Argument::remaining());

        Promise::all([Promise::resolve(1), Promise::resolve(2), Promise::resolve(3)])
            ->then($mock);
    }

    #[\Testo\Test]
    public function testResolveSparseArrayInput(): void
    {
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times(1)->with(\JMac\Testing\Matching\Argument::same([null, 1, null, 1, 1]), \JMac\Testing\Matching\Argument::remaining());

        Promise::all([null, 1, null, 1, 1])
            ->then($mock);
    }

    #[\Testo\Test]
    public function testRejectIfAnyInputPromiseRejects(): void
    {
        $e = new \Exception();
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times(1)->with(\JMac\Testing\Matching\Argument::same($e), \JMac\Testing\Matching\Argument::remaining());

        Promise::all([Promise::resolve(1), Promise::reject($e), Promise::resolve(3)])
            ->then($this->expectCallableNever(), $mock);
    }

    #[\Testo\Test]
    public function testAcceptAPromiseForAnArray(): void
    {
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times(1)->with(\JMac\Testing\Matching\Argument::same([1, 2, 3]), \JMac\Testing\Matching\Argument::remaining());

        Promise::all([Promise::resolve(1), Promise::resolve(2), Promise::resolve(3)])
            ->then($mock);
    }

    #[\Testo\Test]
    public function testPreserveTheOrderOfArrayWhenResolvingAsyncPromises(): void
    {
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times(1)->with(\JMac\Testing\Matching\Argument::same([1, 2, 3]), \JMac\Testing\Matching\Argument::remaining());

        $deferred = new Deferred();

        Promise::all([Promise::resolve(1), $deferred->promise(), Promise::resolve(3)])
            ->then($mock);

        $deferred->resolve(2);
    }
}
