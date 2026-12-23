<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Exception;

use PHPUnit\Framework\TestCase;
use Temporal\Exception\ExceptionInterceptor;
use Temporal\Exception\InvalidSuspendException;

final class ExceptionInterceptorTestCase extends TestCase
{
    public function testDefaultInterceptorRetriesInvalidSuspendException(): void
    {
        self::assertTrue(ExceptionInterceptor::createDefault()->isRetryable(new InvalidSuspendException('suspended')));
    }
}
