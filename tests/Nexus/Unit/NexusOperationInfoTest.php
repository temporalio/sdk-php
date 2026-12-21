<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Nexus\Unit;

use Temporal\Nexus\NexusOperationInfo;
use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\TestCase;

#[CoversClass(NexusOperationInfo::class)]
final class NexusOperationInfoTest extends TestCase
{
    public function testConstructStoresFields(): void
    {
        $ctx = new NexusOperationInfo('ns', 'tq', 'ep');

        self::assertSame('ns', $ctx->namespace);
        self::assertSame('tq', $ctx->taskQueue);
        self::assertSame('ep', $ctx->endpoint);
    }

    public function testDefaultsAreEmpty(): void
    {
        $ctx = new NexusOperationInfo();

        self::assertSame('', $ctx->namespace);
        self::assertSame('', $ctx->taskQueue);
        self::assertSame('', $ctx->endpoint);
    }
}
