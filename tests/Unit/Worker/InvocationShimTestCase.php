<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Worker;

use Temporal\DataConverter\DataConverter;
use Temporal\Worker\ActivityInvocationCache\ActivityInvocationFailure;
use Temporal\Worker\ActivityInvocationCache\ActivityInvocationResult;
use Temporal\Worker\InvocationFailure;
use Temporal\Worker\InvocationResult;

final class InvocationShimTestCase
{
    #[\Testo\Test]
    public function testActivityInvocationResultFactoryReturnsTheShimType(): void
    {
        $result = ActivityInvocationResult::fromValue('x', DataConverter::createDefault());

        \Testo\Assert::instanceOf($result, ActivityInvocationResult::class);
        \Testo\Assert::instanceOf($result, InvocationResult::class);
    }

    #[\Testo\Test]
    public function testActivityInvocationFailureFactoryReturnsTheShimType(): void
    {
        $failure = ActivityInvocationFailure::fromThrowable(new \RuntimeException('boom'));

        \Testo\Assert::instanceOf($failure, ActivityInvocationFailure::class);
        \Testo\Assert::instanceOf($failure, InvocationFailure::class);
        \Testo\Assert::instanceOf($failure->toThrowable(), \RuntimeException::class);
    }
}
