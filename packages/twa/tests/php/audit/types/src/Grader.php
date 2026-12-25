<?php

declare(strict_types=1);

namespace Example\Types;

use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;

#[ActivityInterface]
interface Grader
{
    #[ActivityMethod]
    public function grade(): Grade;
}
