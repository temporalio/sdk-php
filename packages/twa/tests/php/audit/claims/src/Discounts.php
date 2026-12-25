<?php

declare(strict_types=1);

namespace Example\Claims;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Discounts
{
    #[WorkflowMethod]
    public function run()
    {
        $first = rate('first');
        $second = rate('second');

        return [$first, $second];
    }
}
