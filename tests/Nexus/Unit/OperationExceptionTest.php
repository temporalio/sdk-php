<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Nexus\Unit;

use Temporal\Nexus\Exception\OperationException;
use Temporal\Nexus\OperationState;
use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

#[CoversClass(OperationException::class)]
final class OperationExceptionTest extends TestCase
{
    /**
     * @return iterable<string, array{OperationException, string, ?\Throwable, OperationState}>
     */
    public static function factoryProvider(): iterable
    {
        yield 'failed with message' => [
            OperationException::failed('Test failure'),
            'Test failure',
            null,
            OperationState::Failed,
        ];

        $cause = new \RuntimeException('Root cause');
        yield 'failed from cause' => [
            OperationException::failedFromCause($cause),
            'Root cause',
            $cause,
            OperationState::Failed,
        ];

        $cause = new \RuntimeException('Root cause');
        yield 'failed with message and cause' => [
            OperationException::failed('Custom message', $cause),
            'Custom message',
            $cause,
            OperationState::Failed,
        ];

        yield 'canceled with message' => [
            OperationException::canceled('Test cancellation'),
            'Test cancellation',
            null,
            OperationState::Canceled,
        ];

        $cause = new \RuntimeException('Cancellation reason');
        yield 'canceled from cause' => [
            OperationException::canceledFromCause($cause),
            'Cancellation reason',
            $cause,
            OperationState::Canceled,
        ];

        $cause = new \RuntimeException('Cancellation reason');
        yield 'canceled with message and cause' => [
            OperationException::canceled('Custom cancellation message', $cause),
            'Custom cancellation message',
            $cause,
            OperationState::Canceled,
        ];
    }

    #[DataProvider('factoryProvider')]
    public function testFactory(
        OperationException $exception,
        string $message,
        ?\Throwable $previous,
        OperationState $state,
    ): void {
        self::assertSame($message, $exception->getMessage());
        self::assertSame($previous, $exception->getPrevious());
        self::assertSame($state, $exception->state);
    }
}
