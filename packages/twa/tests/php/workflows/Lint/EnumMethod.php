<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class EnumMethod
{
    #[WorkflowMethod]
    public function run()
    {
        $method = Selection::Fixed->value;
        return $this->$method();
    }

    protected function clock(): int
    {
        return time();
    }

    protected function fixed(): int
    {
        return 0;
    }
}
