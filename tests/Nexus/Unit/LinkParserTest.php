<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Nexus\Unit;

use Temporal\Api\Nexus\V1\Link as ProtoLink;
use Temporal\Nexus\Exception\ErrorType;
use Temporal\Nexus\Exception\HandlerException;
use Temporal\Nexus\Exception\NexusException;
use Temporal\Nexus\Link;
use Temporal\Nexus\LinkParser;
use Temporal\Tests\Nexus\Support\ExceptionAssertions;
use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\Attributes\UsesClass;
use PHPUnit\Framework\TestCase;

#[CoversClass(LinkParser::class)]
#[UsesClass(Link::class)]
#[UsesClass(HandlerException::class)]
#[UsesClass(NexusException::class)]
#[UsesClass(ErrorType::class)]
final class LinkParserTest extends TestCase
{
    use ExceptionAssertions;

    public function testFromRawWithoutLinksReturnsEmpty(): void
    {
        self::assertSame([], LinkParser::fromRaw(null));
        self::assertSame([], LinkParser::fromRaw([]));
    }

    public function testFromRawHappyPath(): void
    {
        $links = LinkParser::fromRaw([
            ['url' => 'https://a/1', 'type' => 'com.example.A'],
            ['url' => 'https://a/2', 'type' => 'com.example.B'],
        ]);

        self::assertCount(2, $links);
        self::assertContainsOnlyInstancesOf(Link::class, $links);
        self::assertSame('https://a/1', $links[0]->uri);
        self::assertSame('com.example.A', $links[0]->type);
        self::assertSame('https://a/2', $links[1]->uri);
        self::assertSame('com.example.B', $links[1]->type);
    }

    /**
     * @return iterable<string, array{mixed, string}>
     */
    public static function malformedRawProvider(): iterable
    {
        yield 'non-array payload' => ['not-an-array', 'Nexus links must be an array, got string'];
        yield 'non-object entry' => [
            [['url' => 'https://a', 'type' => 't'], 'bad'],
            'Nexus link at index 1 is not an object (got string)',
        ];
        yield 'string index' => [['key1' => 'bad'], "Nexus link at index 'key1' is not an object (got string)"];
        yield 'missing url' => [[['type' => 't']], 'Nexus link at index 0 has missing or empty "url"'];
        yield 'empty url' => [[['url' => '', 'type' => 't']], 'Nexus link at index 0 has missing or empty "url"'];
        yield 'non-string url' => [[['url' => 42, 'type' => 't']], 'Nexus link at index 0 has missing or empty "url"'];
        yield 'missing type' => [[['url' => 'https://a']], 'Nexus link at index 0 has missing or empty "type"'];
        yield 'empty type' => [[['url' => 'https://a', 'type' => '']], 'Nexus link at index 0 has missing or empty "type"'];
    }

    #[DataProvider('malformedRawProvider')]
    public function testFromRawRejectsMalformedInput(mixed $raw, string $message): void
    {
        $e = self::assertThrown(HandlerException::class, static fn() => LinkParser::fromRaw($raw));

        self::assertSame(ErrorType::BadRequest, $e->errorType);
        self::assertSame($message, $e->getMessage());
    }

    public function testFromProtoEmpty(): void
    {
        self::assertSame([], LinkParser::fromProto([]));
    }

    public function testFromProtoHappyPath(): void
    {
        $proto = (new ProtoLink())
            ->setUrl('https://p/1')
            ->setType('com.example.P');

        $links = LinkParser::fromProto([$proto, $proto]);

        self::assertCount(2, $links);
        self::assertSame('https://p/1', $links[0]->uri);
        self::assertSame('com.example.P', $links[0]->type);
    }

    public function testFromProtoRejectsEmptyUrl(): void
    {
        $proto = (new ProtoLink())->setType('com.example.P');

        $this->expectException(HandlerException::class);
        $this->expectExceptionMessage('Nexus link at proto index 0 has missing or empty "url"');

        LinkParser::fromProto([$proto]);
    }

    public function testFromProtoRejectsEmptyTypeAtItsIndex(): void
    {
        $good = (new ProtoLink())
            ->setUrl('https://ok')
            ->setType('t');
        $bad = (new ProtoLink())
            ->setUrl('https://ok');

        $this->expectException(HandlerException::class);
        $this->expectExceptionMessage('Nexus link at proto index 2 has missing or empty "type"');

        LinkParser::fromProto([$good, $good, $bad]);
    }
}
