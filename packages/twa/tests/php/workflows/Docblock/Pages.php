<?php

declare(strict_types=1);

namespace App\Docblock;

final readonly class Pages
{
    /**
     * @param list<list<string>> $pages
     */
    public function __construct(
        public array $pages,
    ) {}
}
