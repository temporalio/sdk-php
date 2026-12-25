<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class EnumStatic
{
    #[WorkflowMethod]
    public function run()
    {
        $case = ClockChoice::First;
        return $case::read();
    }
}
