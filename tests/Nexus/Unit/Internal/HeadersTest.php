<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Nexus\Unit\Internal;

use Temporal\Nexus\Internal\Headers;
use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

#[CoversClass(Headers::class)]
final class HeadersTest extends TestCase
{
    /**
     * @return iterable<string, array{array<string, string>, array<string, string>}>
     */
    public static function normalizeProvider(): iterable
    {
        yield 'empty' => [[], []];
        yield 'lowercases keys, keeps value case' => [
            ['FOO' => 'bar', 'Content-Type' => 'Application/JSON'],
            ['foo' => 'bar', 'content-type' => 'Application/JSON'],
        ];
        yield 'last value wins on case collision' => [
            ['X-Custom' => 'first', 'x-custom' => 'second'],
            ['x-custom' => 'second'],
        ];
    }

    /**
     * @param array<string, string> $headers
     * @param array<string, string> $expected
     */
    #[DataProvider('normalizeProvider')]
    public function testNormalize(array $headers, array $expected): void
    {
        self::assertSame($expected, Headers::normalize($headers));
    }
}
