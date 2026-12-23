<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DynamicStatic
{
    #[WorkflowMethod]
    public function run(string $name)
    {
        return self::$name();
    }

    private static function read(): int
    {
        return time();
    }
}
