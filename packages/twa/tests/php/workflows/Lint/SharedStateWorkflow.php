<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SharedStateWorkflow
{
    private static int $runs = 0;
    private static array $cache = [];

    #[WorkflowMethod]
    public function run()
    {
        static $calls = 0;
        global $config;
        self::$runs++;
        static::$cache['last'] = $GLOBALS['region'];

        return self::$runs;
    }
}
