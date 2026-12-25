<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StaticStateWorkflow
{
    private static int $runs = 0;

    private static array $log = [];

    private static ?string $last = null;

    #[WorkflowMethod('StaticState')]
    public function run(string $name)
    {
        self::$runs++;
        ++self::$runs;
        self::$runs += 2;
        self::$log[$name][] = 1;
        unset(self::$log['old'][$name]);
        $stored = self::$last = $name;

        return [self::$runs, self::$log, $stored, self::$last];
    }
}
