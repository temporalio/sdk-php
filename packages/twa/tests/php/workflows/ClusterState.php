<?php

declare(strict_types=1);

namespace App;

final class ClusterState
{
    public bool $started = false;
    public bool $shutdown = false;
    public array $nodes = [];
    public array $jobs = [];
}
