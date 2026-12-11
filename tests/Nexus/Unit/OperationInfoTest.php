<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Nexus\Unit;

use Temporal\Nexus\Exception\InvalidArgumentException;
use Temporal\Nexus\OperationInfo;
use Temporal\Nexus\OperationState;
use Temporal\Nexus\Validation\OperationTokenValidator;
use Temporal\Nexus\Validation\PrintableAsciiValidator;
use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\Attributes\UsesClass;
use PHPUnit\Framework\TestCase;

#[CoversClass(OperationInfo::class)]
#[UsesClass(OperationTokenValidator::class)]
#[UsesClass(PrintableAsciiValidator::class)]
#[UsesClass(InvalidArgumentException::class)]
final class OperationInfoTest extends TestCase
{
    /**
     * @return iterable<string, array{OperationState}>
     */
    public static function stateProvider(): iterable
    {
        foreach (OperationState::cases() as $state) {
            yield $state->name => [$state];
        }
    }

    #[DataProvider('stateProvider')]
    public function testConstructsWithTokenAndState(OperationState $state): void
    {
        $info = new OperationInfo('tok-1', $state);

        self::assertSame('tok-1', $info->token);
        self::assertSame($state, $info->state);
    }

    public function testRejectsInvalidToken(): void
    {
        $this->expectException(InvalidArgumentException::class);
        $this->expectExceptionMessage('Operation Token must not be empty');

        new OperationInfo('', OperationState::Succeeded);
    }
}
