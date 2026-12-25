<?php

declare(strict_types=1);

namespace App\Docblock;

use Temporal\Activity\ActivityInterface;

#[ActivityInterface]
interface BasketActivity
{
    public function load(): Basket;

    public function store(Basket $basket): void;
}
