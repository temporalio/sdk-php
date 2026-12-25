<?php

declare(strict_types=1);

namespace App\Real;

final class Shipment
{
    /**
     * @param list<Crate> $crates
     * @param list<Box> $boxes
     */
    public function __construct(
        public \DateTimeInterface $day,
        public array $crates,
        public array $boxes,
    ) {}
}
