<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Nexus\Unit\Validation;

use Temporal\Nexus\Exception\InvalidArgumentException;
use Temporal\Nexus\Validation\PrintableAsciiValidator;
use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

#[CoversClass(PrintableAsciiValidator::class)]
final class PrintableAsciiValidatorTest extends TestCase
{
    public function testRejectsEmpty(): void
    {
        $this->expectException(InvalidArgumentException::class);
        $this->expectExceptionMessage('Thing must not be empty');

        PrintableAsciiValidator::assert('', 'Thing');
    }

    public function testAcceptsFullPrintableRange(): void
    {
        $this->expectNotToPerformAssertions();

        PrintableAsciiValidator::assert(\implode('', \array_map('chr', \range(0x21, 0x7E))), 'Thing');
    }

    /**
     * @return iterable<string, array{string, int, int}>
     */
    public static function badCharProvider(): iterable
    {
        yield 'leading space'   => [' a', 2, 0];
        yield 'embedded space'  => ['a b', 3, 1];
        yield 'tab'             => ["a\tb", 3, 1];
        yield 'newline'         => ["ok\nbad", 6, 2];
        yield 'carriage return' => ["a\rb", 3, 1];
        yield 'null byte'       => ["a\0b", 3, 1];
        yield 'control 0x01'    => ["a\x01b", 3, 1];
        yield 'del'             => ["a\x7Fb", 3, 1];
        yield 'high byte'       => ["a\xFFb", 3, 1];
        yield 'utf-8 multibyte' => ['имя', 6, 0];
    }

    #[DataProvider('badCharProvider')]
    public function testRejectsNonPrintable(string $value, int $bytes, int $offset): void
    {
        $this->expectException(InvalidArgumentException::class);
        $this->expectExceptionMessage(\sprintf(
            'Thing must contain only printable non-whitespace ASCII (0x21–0x7E); got %d bytes, first bad char at offset %d',
            $bytes,
            $offset,
        ));

        PrintableAsciiValidator::assert($value, 'Thing');
    }
}
