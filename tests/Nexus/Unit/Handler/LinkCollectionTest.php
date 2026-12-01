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
use Temporal\Nexus\Handler\LinkCollection;
use Temporal\Nexus\Link;
use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

#[CoversClass(LinkCollection::class)]
final class LinkCollectionTest extends TestCase
{
    /**
     * @return iterable<string, array{array<array-key, mixed>, string}>
     */
    public static function invalidInitialProvider(): iterable
    {
        yield 'integer key' => [
            [new Link('a', 't'), 'not-a-link'],
            'LinkCollection: initial[1] must be a Temporal\Nexus\Link, got string',
        ];
        yield 'string key' => [
            ['k' => 'nope'],
            "LinkCollection: initial['k'] must be a Temporal\\Nexus\\Link, got string",
        ];
    }

    /**
     * @param array<array-key, mixed> $initial
     */
    #[DataProvider('invalidInitialProvider')]
    public function testRejectsNonLinkInInitial(array $initial, string $message): void
    {
        $this->expectException(InvalidArgumentException::class);
        $this->expectExceptionMessage($message);

        new LinkCollection($initial);
    }

    public function testEmptyByDefault(): void
    {
        self::assertSame([], (new LinkCollection())->all());
    }

    public function testAddAppendsInOrder(): void
    {
        $c = new LinkCollection([new Link('a', 'x')]);
        $c->add(new Link('b', 'y'), new Link('c', 'z'));

        $uris = \array_map(static fn(Link $l) => $l->uri, $c->all());
        self::assertSame(['a', 'b', 'c'], $uris);
    }
}
