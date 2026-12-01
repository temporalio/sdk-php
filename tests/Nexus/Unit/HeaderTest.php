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
use Temporal\Nexus\Header;
use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

#[CoversClass(Header::class)]
final class HeaderTest extends TestCase
{
    public function testAllKnownNexusHeaderConstants(): void
    {
        self::assertSame('Request-Timeout', Header::REQUEST_TIMEOUT);
        self::assertSame('Operation-Timeout', Header::OPERATION_TIMEOUT);
        self::assertSame('Nexus-Operation-Id', Header::OPERATION_ID);
        self::assertSame('Nexus-Operation-Token', Header::OPERATION_TOKEN);
        self::assertSame('Nexus-Operation-Start-Time', Header::OPERATION_START_TIME);
        self::assertSame('Nexus-Operation-Close-Time', Header::OPERATION_CLOSE_TIME);
        self::assertSame('Nexus-Operation-State', Header::OPERATION_STATE);
        self::assertSame('Nexus-Request-Id', Header::REQUEST_ID);
        self::assertSame('Nexus-Link', Header::LINK);
        self::assertSame('Nexus-Callback-Url', Header::CALLBACK_URL);
        self::assertSame('Nexus-Callback-Token', Header::CALLBACK_TOKEN);
        self::assertSame('Nexus-Callback-', Header::CALLBACK_PREFIX);
        self::assertSame('Content-Type', Header::CONTENT_TYPE);
        self::assertSame('application/json', Header::CONTENT_TYPE_JSON);
    }

    public function testGetLooksUpByCaseInsensitiveName(): void
    {
        $headers = ['nexus-operation-token' => 'abc123'];

        self::assertSame('abc123', Header::get($headers, Header::OPERATION_TOKEN));
        self::assertSame('abc123', Header::get($headers, 'NEXUS-OPERATION-TOKEN'));
        self::assertSame('abc123', Header::get($headers, 'nexus-operation-token'));
        self::assertNull(Header::get($headers, 'x-unknown'));
        self::assertNull(Header::get([], Header::REQUEST_ID));
    }

    /**
     * @return iterable<string, array{string, string}>
     */
    public static function timeoutProvider(): iterable
    {
        yield 'milliseconds' => ['250ms', '0:0:0.250000'];
        yield 'seconds' => ['30s', '0:0:30.000000'];
        yield 'minutes' => ['2m', '0:2:0.000000'];
    }

    #[DataProvider('timeoutProvider')]
    public function testParseTimeout(string $input, string $expected): void
    {
        $interval = Header::parseTimeout($input);

        self::assertNotNull($interval);
        self::assertSame($expected, $interval->format('%h:%i:%s.%F'));
    }

    public function testParseTimeoutReturnsNullForEmpty(): void
    {
        self::assertNull(Header::parseTimeout(''));
        self::assertNull(Header::parseTimeout('   '));
    }

    /**
     * @return iterable<string, array{string}>
     */
    public static function malformedTimeoutProvider(): iterable
    {
        yield 'unknown unit us' => ['30us'];
        yield 'no unit'         => ['30'];
        yield 'only unit'       => ['ms'];
        yield 'pure garbage'    => ['abc'];
        yield 'trailing junk'   => ['12x'];
    }

    #[DataProvider('malformedTimeoutProvider')]
    public function testParseTimeoutRejectsMalformed(string $input): void
    {
        $this->expectException(InvalidArgumentException::class);
        $this->expectExceptionMessage("Invalid Nexus timeout '{$input}'");

        Header::parseTimeout($input);
    }

    public function testDeadlineFromTimeoutAddsIntervalToNow(): void
    {
        $now = new \DateTimeImmutable('2026-01-01T00:00:00Z');

        $deadline = Header::deadlineFromTimeout('30s', $now);

        self::assertNotNull($deadline);
        self::assertSame('2026-01-01T00:00:30+00:00', $deadline->format('c'));
    }

    public function testDeadlineFromTimeoutReturnsNullForEmpty(): void
    {
        self::assertNull(Header::deadlineFromTimeout(''));
    }

    public function testDeadlineFromTimeoutThrowsOnMalformed(): void
    {
        $this->expectException(InvalidArgumentException::class);
        $this->expectExceptionMessage("Invalid Nexus timeout 'garbage'");

        Header::deadlineFromTimeout('garbage');
    }
}
