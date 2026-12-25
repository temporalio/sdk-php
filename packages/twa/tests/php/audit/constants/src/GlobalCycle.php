<?php

declare(strict_types=1);

namespace Example\Constants;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

const A = B;
const B = A;

#[WorkflowInterface]
final class GlobalCycle
{
    #[WorkflowMethod]
    public function run()
    {
        return A;
    }
}
