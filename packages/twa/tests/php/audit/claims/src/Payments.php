<?php

declare(strict_types=1);

namespace Example\Claims;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Payments
{
    #[WorkflowMethod]
    public function run()
    {
        $first = config('first');
        $second = config('second');

        return [$first, $second];
    }
}
