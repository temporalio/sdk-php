<?php

declare(strict_types=1);

namespace Example\Pair;

use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;

#[ActivityInterface]
interface Steps
{
    #[ActivityMethod]
    public function left(): void;

    #[ActivityMethod]
    public function right(): void;
}
