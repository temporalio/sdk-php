<?php

declare(strict_types=1);

namespace App\Real;

use Temporal\Activity\ActivityInterface;

#[ActivityInterface]
interface ShopActivity
{
    public function deploy(): string;

    public function report(string $text): void;

    public function order();

    public function names(): array;

    public function shipment(): Shipment;

    public function plan(): Plan;

    public function batch(int $offset): BatchResult;
}
