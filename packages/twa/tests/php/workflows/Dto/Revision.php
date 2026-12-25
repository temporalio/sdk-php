<?php

declare(strict_types=1);

namespace App\Dto;

final class Revision
{
    public function __construct(
        public string $account,
        public int $amount,
        public ?Note $note,
    ) {}
}
