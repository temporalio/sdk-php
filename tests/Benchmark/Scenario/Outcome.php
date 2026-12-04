<?php

declare(strict_types=1);

namespace Temporal\Tests\Benchmark\Scenario;

enum Outcome
{
    case Completed;
    case Failed;
    case ContinuedAsNew;
}
