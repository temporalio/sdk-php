<?php

declare(strict_types=1);

namespace Temporal\FeatureParity\Tests\Unit\Source;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Temporal\FeatureParity\Language\Go;
use Temporal\FeatureParity\Language\Java;
use Temporal\FeatureParity\Language\Language;
use Temporal\FeatureParity\Language\Php;
use Temporal\FeatureParity\Language\Python;
use Temporal\FeatureParity\Language\TypeScript;
use Temporal\FeatureParity\Source\TokenIndex;

final class TokenIndexTest extends TestCase
{
    public static function sources(): iterable
    {
        yield 'php' => [new Php(), "<?php\nfunction first() { FirstType; }\nfunction second() { SecondType; }\n"];
        yield 'go' => [new Go(), "package x\nfunc first() { FirstType }\nfunc second() { SecondType }\n"];
        yield 'java' => [new Java(), "class X {\n  public void first() { FirstType; }\n  private static String second() { SecondType; }\n}\n"];
        yield 'kotlin' => [new Java(), "class X {\n  fun first() { FirstType }\n  fun second() { SecondType }\n}\n"];
        yield 'python' => [new Python(), "def first():\n    FirstType\nasync def second():\n    SecondType\n"];
        yield 'typescript' => [new TypeScript(), "export const first = async () => { FirstType; };\nfunction second() { SecondType; }\n"];
    }

    #[DataProvider('sources')]
    public function testSplitsSourceIntoFunctions(Language $language, string $source): void
    {
        $index = TokenIndex::fromSources([$source], $language->functionStart());

        self::assertSame([], \array_intersect_key($index->chunksOf(['FirstType']), $index->chunksOf(['SecondType'])));
        self::assertNotSame([], \array_intersect_key($index->chunksOf(['FirstType']), $index->chunksOf(['first'])));
        self::assertNotSame([], \array_intersect_key($index->chunksOf(['SecondType']), $index->chunksOf(['second'])));
    }

    public function testCollectsChunksOfAllTokens(): void
    {
        $index = TokenIndex::fromSources(["<?php\nfunction a() { Foo; }\nfunction b() { Bar; }\n"], (new Php())->functionStart());

        self::assertSame(2, \count($index->chunksOf(['Foo', 'Bar'])));
        self::assertSame([], $index->chunksOf(['Absent']));
    }
}
