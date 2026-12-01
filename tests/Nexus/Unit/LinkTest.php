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
use Temporal\Nexus\Link;
use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

#[CoversClass(Link::class)]
final class LinkTest extends TestCase
{
    public function testConstruction(): void
    {
        $link = new Link('http://example.com?k=v', 'com.example.MyResource');

        self::assertSame('http://example.com?k=v', $link->uri);
        self::assertSame('com.example.MyResource', $link->type);
    }

    public function testToString(): void
    {
        self::assertSame(
            "Link{uri='http://example.com', type='MyType'}",
            (string) new Link('http://example.com', 'MyType'),
        );
    }

    /**
     * @return iterable<string, array{string, string, string}>
     */
    public static function emptyPartProvider(): iterable
    {
        yield 'empty uri' => ['', 'some-type', 'Link URI must not be empty'];
        yield 'empty type' => ['http://example.com', '', 'Link type must not be empty'];
    }

    #[DataProvider('emptyPartProvider')]
    public function testEmptyPartRejected(string $uri, string $type, string $message): void
    {
        $this->expectException(InvalidArgumentException::class);
        $this->expectExceptionMessage($message);

        new Link($uri, $type);
    }
}
