<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Nexus;

use Symfony\Contracts\HttpClient\HttpClientInterface;

final class NexusHttpClient
{
    public function __construct(
        private readonly HttpClientInterface $http,
    ) {}

    /**
     * @param array<string, string> $headers
     * @return array{int, string, array<string, list<string>>}
     */
    public function post(
        NexusEndpoint $endpoint,
        string $service,
        string $operation,
        mixed $body,
        array $headers = [],
    ): array {
        $response = $this->http->request(
            'POST',
            "/nexus/endpoints/{$endpoint->id}/services/{$service}/{$operation}",
            [
                'headers' => $headers,
                'json' => $body,
                'max_duration' => 30,
            ],
        );

        return [$response->getStatusCode(), $response->getContent(false), $response->getHeaders(false)];
    }
}
