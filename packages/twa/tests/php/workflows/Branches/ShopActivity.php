<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Activity\ActivityInterface;
use Temporal\Api\Common\V1\WorkflowType;

#[ActivityInterface]
interface ShopActivity
{
    public function price(): float;

    public function discount(): ?float;

    public function kind(): WorkflowType;

    public function order();

    public function rows(): array;

    public function refund(): void;

    public function ship(): void;

    public function label(): void;
}
