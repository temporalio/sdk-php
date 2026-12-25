<?php

declare(strict_types=1);

namespace Example\World;

use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;

#[ActivityInterface]
interface Trips
{
    #[ActivityMethod]
    public function book(): void;

    #[ActivityMethod]
    public function cancel(): void;

    #[ActivityMethod]
    public function approve(): void;
}
