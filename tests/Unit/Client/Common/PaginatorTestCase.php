<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Client\Common;

use Generator;
use Temporal\Client\Common\Paginator;

final class PaginatorTestCase
{
    #[\Testo\Test]
    public function testNextPage(): void
    {
        $paginator = Paginator::createFromGenerator($this->createGenerator(), null);

        \Testo\Assert::count($paginator->getPageItems(), 3);
        \Testo\Assert::count($paginator->getNextPage()->getPageItems(), 3);
        \Testo\Assert::notNull($paginator->getNextPage());
        // Next page is cached
        \Testo\Assert::same($paginator->getNextPage(), $paginator->getNextPage());
        \Testo\Assert::notNull($paginator->getNextPage()->getNextPage());
        \Testo\Assert::count($paginator->getNextPage()->getNextPage()->getPageItems(), 1);
        \Testo\Assert::null($paginator->getNextPage()->getNextPage()->getNextPage());
    }

    #[\Testo\Test]
    public function testPageNumber(): void
    {
        $paginator = Paginator::createFromGenerator($this->createGenerator(), null);

        \Testo\Assert::same($paginator->getPageNumber(), 1);
        \Testo\Assert::same($paginator->getNextPage()->getPageNumber(), 2);
        \Testo\Assert::same($paginator->getNextPage()->getNextPage()->getPageNumber(), 3);
    }

    #[\Testo\Test]
    public function testIterator(): void
    {
        $paginator = Paginator::createFromGenerator($this->createGenerator(), null);

        $array = \iterator_to_array($paginator);
        \Testo\Assert::count($array, 7);
    }

    /**
     * @return Generator<array-key, list<int>>
     */
    private function createGenerator(): Generator
    {
        yield [1, 2, 3];
        yield [4, 5, 6];
        yield [7];
    }
}
