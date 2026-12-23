<?php

declare(strict_types=1);

namespace Example\Deep;

use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;

#[ActivityInterface]
interface Steps
{
    #[ActivityMethod]
    public function step(): void;

    #[ActivityMethod]
    public function late(): void;

    #[ActivityMethod]
    public function later(): void;
}
