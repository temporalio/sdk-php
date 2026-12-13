<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Promise;

use JMac\Testing\DoubleInterface;
use React\Promise\CancellablePromiseInterface;
use React\Promise\PromiseInterface;

/**
 * Got from reactphp/promise and modified
 * @link https://github.com/reactphp/promise/blob/f913fb8cceba1e6644b7b90c4bfb678ed8a3ef38/tests/TestCase.php
 * @license MIT
 */
abstract class BaseFunction
{
    protected function expectCallableExactly($amount)
    {
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times($amount);

        return $mock;
    }

    protected function expectCallableOnce()
    {
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->times(1);

        return $mock;
    }

    protected function expectCallableNever(): callable
    {
        $mock = $this->createCallableMock();
        $mock->expects('__invoke')->never();

        return $mock;
    }

    protected function createCallableMock()
    {
        return \JMac\Testing\Double::for(InvokableStub::class);
    }

    protected function setExpectedException($exception, $exceptionMessage = '', $exceptionCode = null)
    {
        $expectation = \Testo\Expect::exception($exception);
        if ($exceptionMessage !== '') {
            $expectation->withMessageContaining($exceptionMessage);
        }
        if ($exceptionCode !== null) {
            $expectation->withCode($exceptionCode);
        }
    }

    protected function creteCancellableMock(): DoubleInterface
    {
        return \interface_exists(CancellablePromiseInterface::class)
            ? \JMac\Testing\Double::for(CancellablePromiseInterface::class)
            : \JMac\Testing\Double::for(PromiseInterface::class);
    }
}
