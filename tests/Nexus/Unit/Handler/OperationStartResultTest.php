<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Nexus\Unit\Handler;

use Temporal\Nexus\Handler\AsyncOperationStartResult;
use Temporal\Nexus\Handler\OperationStartResult;
use Temporal\Nexus\Handler\SyncOperationStartResult;
use Temporal\Nexus\OperationInfo;
use Temporal\Nexus\OperationState;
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
        $info = new OperationInfo('token-123', OperationState::Running);
        $result = OperationStartResult::async($info);

        self::assertInstanceOf(AsyncOperationStartResult::class, $result);
        self::assertSame($info, $result->info);
    }
}
