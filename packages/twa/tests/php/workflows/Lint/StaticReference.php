<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StaticReference
{
    private static int $n = 0;

    #[WorkflowMethod]
    public function run()
    {
        $alias = &self::$n;
        return ++$alias;
    }
}
