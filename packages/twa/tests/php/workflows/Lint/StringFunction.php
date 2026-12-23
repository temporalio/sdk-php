<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StringFunction
{
    #[WorkflowMethod]
    public function run()
    {
        $f = 'time';
        return $f();
    }
}
