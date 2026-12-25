<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;

#[ActivityInterface]
interface ClassStringSteps
{
    #[ActivityMethod('step')]
    public function step(): int;
}
