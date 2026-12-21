<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Nexus\Unit\Handler;

use Temporal\Exception\Failure\TemporalFailure;
use Temporal\Nexus\Exception\ErrorType;
use Temporal\Nexus\Exception\HandlerException;
use Temporal\Nexus\Exception\RetryBehavior;
use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

#[CoversClass(HandlerException::class)]
final class HandlerExceptionTest extends TestCase
{
    public function testCreateWithMessage(): void
    {
        $ex = HandlerException::create(ErrorType::BadRequest, 'Invalid input');

        self::assertSame('Invalid input', $ex->getMessage());
        self::assertSame(ErrorType::BadRequest, $ex->errorType);
        self::assertNull($ex->getPrevious());
        self::assertSame(RetryBehavior::Unspecified, $ex->retryBehavior);
    }

    public function testCreateWithCause(): void
    {
        $cause = new \RuntimeException('Root cause');
        $ex = HandlerException::create(ErrorType::Internal, 'Handler error', $cause);

        self::assertSame('Handler error', $ex->getMessage());
        self::assertSame($cause, $ex->getPrevious());
        self::assertSame(ErrorType::Internal, $ex->errorType);
    }

    public function testFromCauseBuildsMessage(): void
    {
        $cause = new \RuntimeException('boom');
        $ex = HandlerException::fromCause(ErrorType::Internal, $cause);

        self::assertSame('handler error: boom', $ex->getMessage());
        self::assertSame(ErrorType::Internal, $ex->errorType);
        self::assertSame($cause, $ex->getPrevious());
    }

    public function testFromCauseWithEmptyMessageDefaultsToHandlerError(): void
    {
        $ex = HandlerException::fromCause(ErrorType::Internal, new \RuntimeException(''));

        self::assertSame('handler error', $ex->getMessage());
    }

    public function testFromCauseWithRetryBehavior(): void
    {
        $ex = HandlerException::fromCause(ErrorType::BadRequest, new \RuntimeException('Cause'), RetryBehavior::Retryable);

        self::assertSame(RetryBehavior::Retryable, $ex->retryBehavior);
    }

    public function testIsRetryableFromErrorType(): void
    {
        $retryable = [
            ErrorType::RequestTimeout,
            ErrorType::ResourceExhausted,
            ErrorType::Internal,
            ErrorType::Unavailable,
            ErrorType::UpstreamTimeout,
            ErrorType::Unknown,
        ];
        foreach ($retryable as $type) {
            self::assertTrue(HandlerException::create($type, 'x')->isRetryable(), "{$type->value} should be retryable");
        }

        $nonRetryable = [
            ErrorType::BadRequest,
            ErrorType::Unauthenticated,
            ErrorType::Unauthorized,
            ErrorType::NotFound,
            ErrorType::Conflict,
            ErrorType::NotImplemented,
        ];
        foreach ($nonRetryable as $type) {
            self::assertFalse(HandlerException::create($type, 'x')->isRetryable(), "{$type->value} should be non-retryable");
        }

        self::assertSame(\count(ErrorType::cases()), \count($retryable) + \count($nonRetryable));
    }

    /**
     * @return iterable<string, array{ErrorType, RetryBehavior, bool}>
     */
    public static function retryBehaviorOverrideProvider(): iterable
    {
        yield 'retryable overrides non-retryable type' => [ErrorType::BadRequest, RetryBehavior::Retryable, true];
        yield 'non-retryable overrides retryable type' => [ErrorType::Internal, RetryBehavior::NonRetryable, false];
    }

    #[DataProvider('retryBehaviorOverrideProvider')]
    public function testRetryBehaviorOverridesErrorType(ErrorType $type, RetryBehavior $behavior, bool $retryable): void
    {
        $ex = HandlerException::create($type, 'x', retryBehavior: $behavior);

        self::assertSame($behavior, $ex->retryBehavior);
        self::assertSame($retryable, $ex->isRetryable());
    }

    public function testIsInstanceOfTemporalFailure(): void
    {
        $ex = HandlerException::create(ErrorType::Internal, 'x');

        self::assertInstanceOf(TemporalFailure::class, $ex);
        self::assertSame('INTERNAL', $ex->rawErrorType);
    }

    public function testCreateWithUnknownRawErrorType(): void
    {
        $ex = HandlerException::create('CUSTOM_TYPE', 'x');

        self::assertSame(ErrorType::Unknown, $ex->errorType);
        self::assertSame('CUSTOM_TYPE', $ex->rawErrorType);
        self::assertTrue($ex->isRetryable());
    }
}
