<?php

declare(strict_types=1);

namespace Example\Values;

use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;

#[ActivityInterface]
interface Depot
{
    #[ActivityMethod]
    public function ship(): void;

    #[ActivityMethod]
    public function parcel(): ?Parcel;

    #[ActivityMethod]
    public function label(): Label;

    #[ActivityMethod]
    public function truck(): Truck;

    #[ActivityMethod]
    public function claim(): Claim;

    #[ActivityMethod]
    public function approval(): Approval;

    #[ActivityMethod]
    public function permit(): Permit;

    /** @return list<string> */
    #[ActivityMethod]
    public function towns(): array;
}
