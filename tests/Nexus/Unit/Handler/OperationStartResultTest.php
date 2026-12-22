<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Nexus\Unit\Handler;

use Temporal\Nexus\Exception\InvalidArgumentException;
use Temporal\Nexus\Handler\AsyncOperationStartResult;
use Temporal\Nexus\Handler\OperationStartResult;
use Temporal\Nexus\Handler\SyncOperationStartResult;
use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\TestCase;

#[CoversClass(OperationStartResult::class)]
#[CoversClass(SyncOperationStartResult::class)]
#[CoversClass(AsyncOperationStartResult::class)]
final class OperationStartResultTest extends TestCase
{
    public function testSyncCarriesValue(): void
    {
        $result = OperationStartResult::sync('hello');

        self::assertInstanceOf(SyncOperationStartResult::class, $result);
        self::assertSame('hello', $result->value);
    }

    public function testAsyncFactoryReturnsAsyncSubclass(): void
    {
        $result = OperationStartResult::async('token-123');

        self::assertInstanceOf(AsyncOperationStartResult::class, $result);
        self::assertSame('token-123', $result->token);
    }

    public function testAsyncRejectsInvalidToken(): void
    {
        $this->expectExceptionObject(new InvalidArgumentException('Operation Token must not be empty'));

        OperationStartResult::async('');
    }
}
