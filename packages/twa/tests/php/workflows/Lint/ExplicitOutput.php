<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ExplicitOutput
{
    #[WorkflowMethod]
    public function run()
    {
        print_r('a', false);
        var_export('a', return: false);
    }
}
